//! OpenAI Chat Completions, the format ChatGPT, Gemini (its compatible endpoint), OpenRouter,
//! Ollama, LM Studio and many other services understand.

use std::collections::HashMap;
use std::io;

use motor_tools::{base64_encode, ToolDef};
use serde_json::{json, Value};

use crate::{
    check_url, clip, is_local_url, transport_error, AgentError, ErrorKind, SseEvent, StreamDelta,
    StreamResult, ToolCall, ToolOutcome,
};

/// Text that introduces a capture sent after the tool messages (tool messages carry no images).
pub const CAPTURE_NOTE: &str = "Capture of the view requested with capture_frame.";

/// Where replies are requested. `base_url` already ends in the API version (`…/v1`).
pub fn chat_url(base_url: &str) -> String {
    format!("{}/chat/completions", base_url.trim_end_matches('/'))
}

/// `Authorization: Bearer <key>`, or nothing when there is no key (local models).
pub fn key_header(key: Option<&str>) -> Option<(String, String)> {
    let key = key.map(str::trim).filter(|k| !k.is_empty())?;
    Some(("authorization".to_string(), format!("Bearer {key}")))
}

/// Headers (without the key) and JSON body of a streamed Chat Completions request.
pub fn request(
    model: &str,
    system: &str,
    tools: &[ToolDef],
    history: &[Value],
) -> (Vec<(String, String)>, Value) {
    let headers = vec![("content-type".to_string(), "application/json".to_string())];
    let mut messages = vec![json!({"role": "system", "content": system})];
    messages.extend(history.iter().cloned());
    let tools: Vec<Value> = tools
        .iter()
        .map(|t| {
            json!({"type": "function", "function": {"name": t.name,
                "description": t.description, "parameters": t.input_schema}})
        })
        .collect();
    let body = json!({"model": model, "stream": true, "messages": messages, "tools": tools});
    (headers, body)
}

/// Rebuilds the assistant message from a Chat Completions stream. Tool calls keep every field
/// the provider sent (Gemini's thought signatures must come back); reasoning text is shown as
/// progress and never echoed.
pub fn read_stream<I>(
    events: I,
    provider: &str,
    on: &mut dyn FnMut(StreamDelta),
) -> Result<StreamResult, AgentError>
where
    I: IntoIterator<Item = io::Result<SseEvent>>,
{
    let mut text = String::new();
    let mut calls: Vec<Value> = Vec::new();
    let mut by_index: HashMap<u64, usize> = HashMap::new();
    let mut finish: Option<String> = None;
    let mut done = false;

    for event in events {
        let event = event.map_err(|e| {
            AgentError::new(
                ErrorKind::Network,
                provider,
                format!("stream read failed: {e}"),
            )
        })?;
        let data = event.data.trim();
        if data == "[DONE]" {
            done = true;
            break;
        }
        let chunk: Value = serde_json::from_str(data).map_err(|e| {
            AgentError::new(
                ErrorKind::Other,
                provider,
                format!("stream chunk is not JSON ({e}): {}", clip(data, 500)),
            )
        })?;
        if chunk.get("error").is_some_and(|e| !e.is_null()) {
            return Err(AgentError::new(
                kind_for(None, &chunk),
                provider,
                format!("stream error: {}", clip(data, 2000)),
            ));
        }
        let choice = &chunk["choices"][0];
        let delta = &choice["delta"];
        if let Some(piece) = delta["content"].as_str().filter(|s| !s.is_empty()) {
            text.push_str(piece);
            on(StreamDelta::Text(piece.to_string()));
        }
        for key in ["reasoning_content", "reasoning"] {
            if let Some(note) = delta[key].as_str().filter(|s| !s.is_empty()) {
                on(StreamDelta::Progress(note.to_string()));
            }
        }
        for fragment in delta["tool_calls"].as_array().into_iter().flatten() {
            merge_tool_call(&mut calls, &mut by_index, fragment);
        }
        if let Some(reason) = choice["finish_reason"].as_str() {
            finish = Some(reason.to_string());
        }
    }
    if !done && finish.is_none() {
        return Err(AgentError::new(
            ErrorKind::Network,
            provider,
            "stream ended early (no [DONE] and no finish_reason)",
        ));
    }

    let mut tool_calls = Vec::new();
    for (pos, call) in calls.iter_mut().enumerate() {
        if !call["id"].as_str().is_some_and(|id| !id.is_empty()) {
            call["id"] = json!(format!("call_{pos}"));
        }
        if !call["type"].is_string() {
            call["type"] = json!("function");
        }
        let raw = call["function"]["arguments"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let input = if raw.trim().is_empty() {
            call["function"]["arguments"] = json!("{}");
            Ok(json!({}))
        } else {
            match serde_json::from_str::<Value>(&raw) {
                Ok(v) if v.is_object() => Ok(v),
                _ => Err(raw),
            }
        };
        tool_calls.push(ToolCall {
            id: call["id"].as_str().unwrap_or("").to_string(),
            name: call["function"]["name"].as_str().unwrap_or("").to_string(),
            input,
        });
    }

    let mut message = json!({"role": "assistant"});
    message["content"] = if text.is_empty() && !calls.is_empty() {
        Value::Null
    } else {
        json!(text)
    };
    if !calls.is_empty() {
        message["tool_calls"] = Value::Array(calls);
    }
    Ok(StreamResult {
        message,
        stop_reason: finish.unwrap_or_else(|| "stop".to_string()),
        tool_calls,
    })
}

/// Folds one streamed tool-call fragment into the calls built so far: matched by `index`,
/// else by `id`, else it starts a new call.
fn merge_tool_call(calls: &mut Vec<Value>, by_index: &mut HashMap<u64, usize>, fragment: &Value) {
    let id = fragment["id"].as_str().filter(|id| !id.is_empty());
    let existing = match fragment["index"].as_u64() {
        Some(index) => by_index.get(&index).copied(),
        None => id.and_then(|id| calls.iter().position(|c| c["id"] == id)),
    };
    let pos = existing.unwrap_or_else(|| {
        calls.push(json!({"function": {}}));
        calls.len() - 1
    });
    if let Some(index) = fragment["index"].as_u64() {
        by_index.insert(index, pos);
    }
    let Some(fields) = fragment.as_object() else {
        return;
    };
    let call = &mut calls[pos];
    for (key, value) in fields {
        match key.as_str() {
            "index" => {}
            "id" | "type" => {
                if value.as_str().is_some_and(|s| !s.is_empty()) {
                    call[key] = value.clone();
                }
            }
            "function" => {
                for (fkey, fvalue) in value.as_object().into_iter().flatten() {
                    let function = &mut call["function"];
                    match fkey.as_str() {
                        "name" if fvalue.as_str().is_some_and(|s| !s.is_empty()) => {
                            function["name"] = fvalue.clone();
                        }
                        "name" => {}
                        "arguments" => {
                            let mut args = function["arguments"].as_str().unwrap_or("").to_string();
                            args.push_str(fvalue.as_str().unwrap_or(""));
                            function["arguments"] = json!(args);
                        }
                        _ => deep_merge(&mut function[fkey.as_str()], fvalue),
                    }
                }
            }
            _ => deep_merge(&mut call[key.as_str()], value),
        }
    }
}

/// Objects merge key by key; anything else replaces.
fn deep_merge(target: &mut Value, source: &Value) {
    match (target.as_object_mut(), source.as_object()) {
        (Some(target), Some(source)) => {
            for (key, value) in source {
                deep_merge(target.entry(key.clone()).or_insert(Value::Null), value);
            }
        }
        _ => *target = source.clone(),
    }
}

/// One `tool` message per call, `(tool_call_id, outcome)`, then one user message with the
/// captures, because tool messages cannot carry images.
pub fn tool_results(results: &[(String, ToolOutcome)]) -> Vec<Value> {
    let mut messages: Vec<Value> = results
        .iter()
        .map(|(id, outcome)| {
            let text = if outcome.text.trim().is_empty() {
                "(no output)".to_string()
            } else if outcome.is_error {
                format!("Error: {}", outcome.text)
            } else {
                outcome.text.clone()
            };
            json!({"role": "tool", "tool_call_id": id, "content": text})
        })
        .collect();
    let images: Vec<Value> = results
        .iter()
        .filter_map(|(_, outcome)| outcome.image_png.as_ref())
        .map(|png| {
            json!({"type": "image_url",
                "image_url": {"url": format!("data:image/png;base64,{}", base64_encode(png))}})
        })
        .collect();
    if !images.is_empty() {
        let mut content = vec![json!({"type": "text", "text": CAPTURE_NOTE})];
        content.extend(images);
        messages.push(json!({"role": "user", "content": content}));
    }
    messages
}

/// Adds the person's words, joining a trailing user message so roles alternate even on
/// strict local servers.
pub fn push_user_text(history: &mut Vec<Value>, text: &str) {
    if let Some(last) = history.last_mut().filter(|m| m["role"] == "user") {
        match last.get_mut("content") {
            Some(Value::String(old)) => {
                old.push_str("\n\n");
                old.push_str(text);
            }
            Some(Value::Array(parts)) => parts.push(json!({"type": "text", "text": text})),
            _ => last["content"] = json!(text),
        }
        return;
    }
    history.push(json!({"role": "user", "content": text}));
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
    // Gemini wraps the error in a one-element list.
    let value = match value {
        Value::Array(items) => items.first().unwrap_or(&Value::Null),
        other => other,
    };
    let error = &value["error"];
    let as_text = |v: &Value| match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };
    let code = as_text(&error["code"]);
    let ty = as_text(&error["type"]);
    let message = match error {
        Value::String(s) => s.clone(),
        _ => as_text(&error["message"]),
    }
    .to_lowercase();
    let status = status.unwrap_or(0);
    let bad_key = message.contains("api key")
        && ["not valid", "invalid", "incorrect"]
            .iter()
            .any(|w| message.contains(w));
    if matches!(status, 401 | 403) || code == "invalid_api_key" || bad_key {
        ErrorKind::InvalidKey
    } else if status == 402
        || code == "402"
        || [&code, &ty]
            .iter()
            .any(|s| s.contains("insufficient_quota"))
    {
        ErrorKind::NoCredit
    } else if status == 429 || code == "429" {
        ErrorKind::RateLimited
    } else if status >= 500 || (code.len() == 3 && code.starts_with('5')) {
        ErrorKind::Overloaded
    } else if status == 404 || code == "model_not_found" {
        ErrorKind::ModelNotFound
    } else if matches!(status, 400 | 0) && message.contains("tool") && message.contains("support") {
        ErrorKind::NoToolSupport
    } else if code == "context_length_exceeded" || ty == "context_length_exceeded" {
        ErrorKind::ContextTooLong
    } else {
        ErrorKind::Other
    }
}

/// The model ids offered at `<base_url>/models`. Gemini's `models/` prefix is removed.
pub fn list_models(
    agent: &ureq::Agent,
    base_url: &str,
    key: Option<&str>,
    provider: &str,
) -> Result<Vec<String>, AgentError> {
    let base = base_url.trim_end_matches('/');
    check_url(base, provider)?;
    let local = is_local_url(base);
    let secret = key.unwrap_or("");
    let fail = |e: ureq::Error| transport_error(e, provider, local).redact(secret);
    let mut req = agent.get(format!("{base}/models"));
    if let Some((name, value)) = key_header(key) {
        req = req.header(name, value);
    }
    let mut resp = req.call().map_err(fail)?;
    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().map_err(fail)?;
    if !(200..300).contains(&status) {
        return Err(classify(status, &body, provider)
            .with_local(local)
            .redact(secret));
    }
    let list: Value = serde_json::from_str(&body).map_err(|e| {
        AgentError::new(
            ErrorKind::Other,
            provider,
            format!("model list is not JSON: {e}"),
        )
    })?;
    Ok(list["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["id"].as_str())
        .map(|id| id.strip_prefix("models/").unwrap_or(id).to_string())
        .collect())
}
