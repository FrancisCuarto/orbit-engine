//! Anthropic Messages API over raw HTTP (Rust has no official SDK).

use std::collections::BTreeMap;
use std::io;

use motor_tools::{base64_encode, ToolDef};
use serde_json::{json, Value};

use crate::{
    check_url, clip, is_local_url, transport_error, AgentError, ErrorKind, Profile, SseEvent,
    StreamDelta, StreamResult, ToolCall, ToolOutcome,
};

pub const API_VERSION: &str = "2026-10-21";
pub const DEFAULT_MODEL: &str = "claude-opus-5-5";
pub const DEFAULT_BASE_URL: &str = "https://api.anthropic.com";
/// Server-side refusal fallback, progress-note thinking display and thinking block binding.
pub const BETAS: &str = "server-side-fallback-2026-07-01,thinking-display-updates-2026-08-18,thinking-binding-controls-2026-08-01";
const FULL_MAX_TOKENS: u32 = 64000;
const BASIC_MAX_TOKENS: u32 = 8192;
const MAX_MODEL_PAGES: usize = 20;

/// Where replies are requested.
pub fn messages_url(base_url: &str) -> String {
    format!("{}/v1/messages", base_url.trim_end_matches('/'))
}

/// The header that carries the key; kept apart so request headers can be logged safely.
pub fn key_header(key: &str) -> (String, String) {
    ("x-api-key".to_string(), key.to_string())
}

/// Headers (without the key) and JSON body of a streamed Messages request.
pub fn request(
    model: &str,
    system: &str,
    tools: &[ToolDef],
    history: &[Value],
    profile: Profile,
) -> (Vec<(String, String)>, Value) {
    let mut headers = vec![
        ("anthropic-version".to_string(), API_VERSION.to_string()),
        ("content-type".to_string(), "application/json".to_string()),
    ];
    let tools: Vec<Value> = tools
        .iter()
        .map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.input_schema}))
        .collect();
    let max_tokens = match profile {
        Profile::Full => FULL_MAX_TOKENS,
        Profile::Basic => BASIC_MAX_TOKENS,
    };
    let mut body = json!({
        "model": model,
        "max_tokens": max_tokens,
        "stream": true,
        "system": [{"type": "text", "text": system}],
        "tools": tools,
        "messages": history,
    });
    if profile == Profile::Full {
        headers.push(("anthropic-beta".to_string(), BETAS.to_string()));
        body["thinking"] = json!({
            "type": "adaptive",
            "display": "updates",
            "block_binding": {"prefix_mismatch_behavior": "drop_block"},
        });
        body["fallbacks"] = json!("default");
        body["cache_control"] = json!({"type": "ephemeral"});
    }
    (headers, body)
}

/// Rebuilds the assistant message from a Messages stream, reporting text and progress as it
/// arrives. Every block is kept as received, with these exceptions the API requires:
/// after a mid-output fallback, only `text` and `fallback` blocks before the last `fallback`
/// block are echoed (and their tool calls are not run); empty `text` blocks are dropped.
pub fn read_stream<I>(
    events: I,
    provider: &str,
    on: &mut dyn FnMut(StreamDelta),
) -> Result<StreamResult, AgentError>
where
    I: IntoIterator<Item = io::Result<SseEvent>>,
{
    let mut blocks: BTreeMap<u64, Value> = BTreeMap::new();
    let mut partial_json: BTreeMap<u64, String> = BTreeMap::new();
    let mut bad_input: BTreeMap<u64, String> = BTreeMap::new();
    let mut stop_reason = String::new();
    let mut finished = false;

    for event in events {
        let event = event.map_err(|e| {
            AgentError::new(
                ErrorKind::Network,
                provider,
                format!("stream read failed: {e}"),
            )
        })?;
        let data: Value = serde_json::from_str(&event.data).map_err(|e| {
            AgentError::new(
                ErrorKind::Other,
                provider,
                format!("stream event is not JSON ({e}): {}", clip(&event.data, 500)),
            )
        })?;
        let kind = data["type"]
            .as_str()
            .or(event.event.as_deref())
            .unwrap_or("");
        let index = data["index"].as_u64().unwrap_or(0);
        match kind {
            "content_block_start" => {
                blocks.insert(index, data["content_block"].clone());
            }
            "content_block_delta" => {
                let delta = &data["delta"];
                match delta["type"].as_str().unwrap_or("") {
                    "input_json_delta" => partial_json
                        .entry(index)
                        .or_default()
                        .push_str(delta["partial_json"].as_str().unwrap_or("")),
                    other => {
                        match other {
                            "text_delta" => {
                                on(StreamDelta::Text(str_field(delta, "text")));
                            }
                            "thinking_delta" => {
                                on(StreamDelta::Progress(str_field(delta, "thinking")));
                            }
                            _ => {}
                        }
                        if let Some(block) = blocks.get_mut(&index) {
                            merge_delta(block, delta);
                        }
                    }
                }
            }
            "content_block_stop" => {
                if let (Some(raw), Some(block)) =
                    (partial_json.remove(&index), blocks.get_mut(&index))
                {
                    if raw.trim().is_empty() {
                        block["input"] = json!({});
                    } else {
                        match serde_json::from_str::<Value>(&raw) {
                            Ok(input) if input.is_object() => block["input"] = input,
                            _ => {
                                block["input"] = json!({});
                                bad_input.insert(index, raw);
                            }
                        }
                    }
                }
            }
            "message_delta" => {
                if let Some(reason) = data["delta"]["stop_reason"].as_str() {
                    stop_reason = reason.to_string();
                }
            }
            "message_stop" => {
                finished = true;
                break;
            }
            "error" => {
                let kind = kind_for(None, &data);
                return Err(AgentError::new(
                    kind,
                    provider,
                    format!("stream error: {}", clip(&event.data, 2000)),
                ));
            }
            _ => {}
        }
    }
    if !finished {
        return Err(AgentError::new(
            ErrorKind::Network,
            provider,
            "stream ended early (no message_stop)",
        ));
    }

    let ordered: Vec<(u64, Value)> = blocks.into_iter().collect();
    let last_fallback = ordered.iter().rposition(|(_, b)| b["type"] == "fallback");
    let mut content = Vec::new();
    let mut tool_calls = Vec::new();
    for (pos, (index, block)) in ordered.into_iter().enumerate() {
        let ty = block["type"].as_str().unwrap_or("");
        let before_fallback = last_fallback.is_some_and(|f| pos < f);
        if before_fallback && !matches!(ty, "text" | "fallback") {
            continue;
        }
        if ty == "text" && block["text"].as_str().unwrap_or("").trim().is_empty() {
            continue;
        }
        if ty == "tool_use" {
            tool_calls.push(ToolCall {
                id: str_field(&block, "id"),
                name: str_field(&block, "name"),
                input: match bad_input.remove(&index) {
                    Some(raw) => Err(raw),
                    None => Ok(block["input"].clone()),
                },
            });
        }
        content.push(block);
    }
    Ok(StreamResult {
        message: json!({"role": "assistant", "content": content}),
        stop_reason,
        tool_calls,
    })
}

fn str_field(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or("").to_string()
}

/// Applies a delta to its block: string fields are appended to the same-named string field,
/// anything else replaces it. The delta's own `type` is not copied.
fn merge_delta(block: &mut Value, delta: &Value) {
    let (Some(block), Some(delta)) = (block.as_object_mut(), delta.as_object()) else {
        return;
    };
    for (key, value) in delta {
        if key == "type" {
            continue;
        }
        match (block.get_mut(key), value.as_str()) {
            (Some(Value::String(existing)), Some(more)) => existing.push_str(more),
            _ => {
                block.insert(key.clone(), value.clone());
            }
        }
    }
}

/// The user message that answers a set of tool calls, `(tool_use_id, outcome)`.
pub fn tool_results(results: &[(String, ToolOutcome)]) -> Value {
    let content: Vec<Value> = results
        .iter()
        .map(|(id, outcome)| {
            let mut parts = Vec::new();
            if !outcome.text.trim().is_empty() {
                parts.push(json!({"type": "text", "text": outcome.text}));
            }
            if let Some(png) = &outcome.image_png {
                parts.push(json!({"type": "image", "source": {"type": "base64",
                    "media_type": "image/png", "data": base64_encode(png)}}));
            }
            if parts.is_empty() {
                parts.push(json!({"type": "text", "text": "(no output)"}));
            }
            json!({"type": "tool_result", "tool_use_id": id, "content": parts,
                "is_error": outcome.is_error})
        })
        .collect();
    json!({"role": "user", "content": content})
}

/// Adds the person's words. Roles must alternate, so text that follows a user message (for
/// example tool results left by a stopped reply) joins that message.
pub fn push_user_text(history: &mut Vec<Value>, text: &str) {
    let block = json!({"type": "text", "text": text});
    if let Some(last) = history.last_mut().filter(|m| m["role"] == "user") {
        match last.get_mut("content") {
            Some(Value::Array(items)) => items.push(block),
            Some(Value::String(old)) => {
                let old = std::mem::take(old);
                last["content"] = json!([{"type": "text", "text": old}, block]);
            }
            _ => last["content"] = json!([block]),
        }
        return;
    }
    history.push(json!({"role": "user", "content": [block]}));
}

/// Turns an error response into an [`AgentError`].
pub fn classify(status: u16, body: &str, provider: &str) -> AgentError {
    let value: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    AgentError::new(
        kind_for(Some(status), &value),
        provider,
        format!("HTTP {status}: {}", clip(body, 2000)),
    )
    .with_status(status)
}

fn kind_for(status: Option<u16>, value: &Value) -> ErrorKind {
    let error = &value["error"];
    let ty = error["type"].as_str().unwrap_or("");
    let code = error["details"]["error_code"].as_str().unwrap_or("");
    let message = error["message"].as_str().unwrap_or("");
    let status = status.unwrap_or(0);
    if code == "enforced_spend_limit_reached" {
        ErrorKind::NoCredit
    } else if matches!(ty, "authentication_error" | "permission_error")
        || matches!(status, 401 | 403)
    {
        ErrorKind::InvalidKey
    } else if ty == "billing_error" || status == 402 {
        ErrorKind::NoCredit
    } else if ty == "rate_limit_error" || status == 429 {
        ErrorKind::RateLimited
    } else if matches!(ty, "overloaded_error" | "api_error" | "timeout_error") || status >= 500 {
        ErrorKind::Overloaded
    } else if ty == "not_found_error" || status == 404 {
        ErrorKind::ModelNotFound
    } else if ty == "request_too_large" || status == 413 || message.contains("prompt is too long") {
        ErrorKind::ContextTooLong
    } else {
        ErrorKind::Other
    }
}

/// Every model id the key can use, following the pages of `GET /v1/models`.
pub fn list_models(
    agent: &ureq::Agent,
    base_url: &str,
    key: &str,
    provider: &str,
) -> Result<Vec<String>, AgentError> {
    let base = base_url.trim_end_matches('/');
    check_url(base, provider)?;
    let local = is_local_url(base);
    let mut ids = Vec::new();
    let mut after: Option<String> = None;
    for _ in 0..MAX_MODEL_PAGES {
        let mut url = format!("{base}/v1/models?limit=100");
        if let Some(after) = &after {
            url.push_str("&after_id=");
            url.push_str(after);
        }
        let fail = |e: ureq::Error| transport_error(e, provider, local).redact(key);
        let mut resp = agent
            .get(&url)
            .header("x-api-key", key)
            .header("anthropic-version", API_VERSION)
            .call()
            .map_err(fail)?;
        let status = resp.status().as_u16();
        let body = resp.body_mut().read_to_string().map_err(fail)?;
        if !(200..300).contains(&status) {
            return Err(classify(status, &body, provider)
                .with_local(local)
                .redact(key));
        }
        let page: Value = serde_json::from_str(&body).map_err(|e| {
            AgentError::new(
                ErrorKind::Other,
                provider,
                format!("model list is not JSON: {e}"),
            )
        })?;
        for model in page["data"].as_array().into_iter().flatten() {
            if let Some(id) = model["id"].as_str() {
                ids.push(id.to_string());
            }
        }
        let next = page["last_id"].as_str();
        if page["has_more"] != true || next.is_none() || next == after.as_deref() {
            break;
        }
        after = next.map(str::to_string);
    }
    Ok(ids)
}
