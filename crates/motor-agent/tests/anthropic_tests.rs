use motor_agent::anthropic;
use motor_agent::testing::{FakeResponse, FakeServer};
use motor_agent::{
    http_agent, ErrorKind, Profile, SseReader, StreamDelta, StreamResult, ToolCall, ToolOutcome,
};
use motor_tools::{tool_defs, ToolSet};
use serde_json::{json, Value};

const BETAS: &str = "server-side-fallback-2026-07-01,thinking-display-updates-2026-08-18,thinking-binding-controls-2026-08-01";

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

fn history() -> Vec<Value> {
    vec![json!({"role": "user", "content": [{"type": "text", "text": "Agrega un enemigo"}]})]
}

/// An SSE body from `(event name, data)` pairs, as the Messages API streams it.
fn sse(events: &[(&str, Value)]) -> String {
    events
        .iter()
        .map(|(name, data)| format!("event: {name}\ndata: {data}\n\n"))
        .collect()
}

fn read(
    body: &str,
) -> (
    Result<StreamResult, motor_agent::AgentError>,
    Vec<StreamDelta>,
) {
    let mut deltas = Vec::new();
    let result = anthropic::read_stream(SseReader::new(body.as_bytes()), "Claude", &mut |d| {
        deltas.push(d)
    });
    (result, deltas)
}

fn block_start(index: u64, block: Value) -> (&'static str, Value) {
    (
        "content_block_start",
        json!({"type": "content_block_start", "index": index, "content_block": block}),
    )
}

fn delta(index: u64, delta: Value) -> (&'static str, Value) {
    (
        "content_block_delta",
        json!({"type": "content_block_delta", "index": index, "delta": delta}),
    )
}

fn block_stop(index: u64) -> (&'static str, Value) {
    (
        "content_block_stop",
        json!({"type": "content_block_stop", "index": index}),
    )
}

fn message_start() -> (&'static str, Value) {
    (
        "message_start",
        json!({"type": "message_start", "message": {"id": "msg_1", "type": "message",
            "role": "assistant", "content": [], "model": "claude-opus-5-5", "stop_reason": null,
            "usage": {"input_tokens": 10, "output_tokens": 1}}}),
    )
}

fn message_end(stop_reason: &str) -> Vec<(&'static str, Value)> {
    vec![
        (
            "message_delta",
            json!({"type": "message_delta", "delta": {"stop_reason": stop_reason,
                "stop_sequence": null}, "usage": {"output_tokens": 50}}),
        ),
        ("message_stop", json!({"type": "message_stop"})),
    ]
}

#[test]
fn full_request_has_version_betas_and_game_tools() {
    let tools = tool_defs(ToolSet::Assistant { images: true });
    let (headers, body) = anthropic::request(
        "claude-opus-5-5",
        "Eres el asistente.",
        &tools,
        &history(),
        Profile::Full,
    );
    assert_eq!(header(&headers, "anthropic-version"), Some("2026-10-21"));
    assert_eq!(header(&headers, "anthropic-beta"), Some(BETAS));
    assert_eq!(header(&headers, "content-type"), Some("application/json"));
    assert_eq!(
        header(&headers, "x-api-key"),
        None,
        "the key is added later"
    );

    assert_eq!(body["model"], "claude-opus-5-5");
    assert_eq!(body["max_tokens"], 64000);
    assert_eq!(body["stream"], true);
    assert_eq!(
        body["system"],
        json!([{"type": "text", "text": "Eres el asistente."}])
    );
    assert_eq!(
        body["thinking"],
        json!({"type": "adaptive", "display": "updates",
            "block_binding": {"prefix_mismatch_behavior": "drop_block"}})
    );
    assert_eq!(body["fallbacks"], "default");
    assert_eq!(body["cache_control"], json!({"type": "ephemeral"}));
    assert_eq!(body["messages"], json!(history()));

    let names: Vec<&str> = body["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    let expected: Vec<&str> = tools.iter().map(|t| t.name).collect();
    assert_eq!(names, expected);
    assert!(names.contains(&"capture_frame"));
    assert!(!names.contains(&"save_scene") && !names.contains(&"load_scene"));
    for tool in body["tools"].as_array().unwrap() {
        assert!(tool["description"].is_string());
        assert_eq!(tool["input_schema"]["type"], "object");
    }
}

#[test]
fn basic_request_omits_betas_and_thinking() {
    let tools = tool_defs(ToolSet::Assistant { images: false });
    let (headers, body) =
        anthropic::request("claude-opus-5-5", "S", &tools, &history(), Profile::Basic);
    assert_eq!(header(&headers, "anthropic-version"), Some("2026-10-21"));
    assert_eq!(header(&headers, "anthropic-beta"), None);
    assert_eq!(body["max_tokens"], 8192);
    assert_eq!(body["stream"], true);
    for absent in ["thinking", "fallbacks", "cache_control"] {
        assert!(body.get(absent).is_none(), "{absent} must not be sent");
    }
    let mut keys: Vec<&str> = body
        .as_object()
        .unwrap()
        .keys()
        .map(|k| k.as_str())
        .collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "max_tokens",
            "messages",
            "model",
            "stream",
            "system",
            "tools"
        ]
    );
}

#[test]
fn stream_rebuilds_blocks_verbatim() {
    let fallback = json!({"type": "fallback", "from": {"model": "claude-opus-5-5"},
        "to": {"model": "claude-opus-5"}});
    let mut events = vec![
        message_start(),
        block_start(0, fallback.clone()),
        block_stop(0),
        block_start(
            1,
            json!({"type": "thinking", "thinking": "", "signature": ""}),
        ),
        delta(
            1,
            json!({"type": "thinking_delta", "thinking": "Miro la escena"}),
        ),
        delta(1, json!({"type": "signature_delta", "signature": "c2ln"})),
        delta(1, json!({"type": "signature_delta", "signature": "PT0="})),
        block_stop(1),
        block_start(2, json!({"type": "text", "text": ""})),
        delta(2, json!({"type": "text_delta", "text": "Listo, "})),
        delta(
            2,
            json!({"type": "text_delta", "text": "agrego un enemigo."}),
        ),
        block_stop(2),
        block_start(3, json!({"type": "mystery", "note": "a"})),
        delta(3, json!({"type": "mystery_delta", "note": "b", "extra": 1})),
        block_stop(3),
        block_start(
            4,
            json!({"type": "tool_use", "id": "toolu_1", "name": "apply_patch", "input": {}}),
        ),
        delta(
            4,
            json!({"type": "input_json_delta", "partial_json": "{\"patch_"}),
        ),
        delta(
            4,
            json!({"type": "input_json_delta", "partial_json": "str\": \"add enemy"}),
        ),
        delta(
            4,
            json!({"type": "input_json_delta", "partial_json": " at 3,0\"}"}),
        ),
        block_stop(4),
        ("ping", json!({"type": "ping"})),
    ];
    events.extend(message_end("tool_use"));
    let (result, deltas) = read(&sse(&events));
    let result = result.unwrap();

    assert_eq!(
        result.message,
        json!({"role": "assistant", "content": [
            fallback,
            {"type": "thinking", "thinking": "Miro la escena", "signature": "c2lnPT0="},
            {"type": "text", "text": "Listo, agrego un enemigo."},
            {"type": "mystery", "note": "ab", "extra": 1},
            {"type": "tool_use", "id": "toolu_1", "name": "apply_patch",
                "input": {"patch_str": "add enemy at 3,0"}},
        ]})
    );
    assert_eq!(
        deltas,
        vec![
            StreamDelta::Progress("Miro la escena".into()),
            StreamDelta::Text("Listo, ".into()),
            StreamDelta::Text("agrego un enemigo.".into()),
        ]
    );
    assert_eq!(result.stop_reason, "tool_use");
    assert_eq!(
        result.tool_calls,
        vec![ToolCall {
            id: "toolu_1".into(),
            name: "apply_patch".into(),
            input: Ok(json!({"patch_str": "add enemy at 3,0"})),
        }]
    );
}

#[test]
fn tool_input_that_is_not_json_is_kept_raw_and_echoed_empty() {
    let mut events = vec![
        message_start(),
        block_start(
            0,
            json!({"type": "tool_use", "id": "toolu_1", "name": "simulate", "input": {}}),
        ),
        delta(
            0,
            json!({"type": "input_json_delta", "partial_json": "{\"ticks\": "}),
        ),
        block_stop(0),
        block_start(
            1,
            json!({"type": "tool_use", "id": "toolu_2", "name": "get_feedback", "input": {}}),
        ),
        block_stop(1),
    ];
    events.extend(message_end("tool_use"));
    let result = read(&sse(&events)).0.unwrap();
    assert_eq!(result.message["content"][0]["input"], json!({}));
    assert_eq!(result.tool_calls[0].input, Err("{\"ticks\": ".to_string()));
    assert_eq!(result.tool_calls[1].input, Ok(json!({})));
}

#[test]
fn mid_output_fallback_omits_thinking_and_tool_use_before_it() {
    let fallback = json!({"type": "fallback", "from": {"model": "claude-opus-5-5"},
        "to": {"model": "claude-opus-5"}});
    let mut events = vec![
        message_start(),
        block_start(
            0,
            json!({"type": "thinking", "thinking": "a", "signature": "s1"}),
        ),
        block_stop(0),
        block_start(1, json!({"type": "text", "text": "Parcial"})),
        block_stop(1),
        block_start(
            2,
            json!({"type": "tool_use", "id": "toolu_old", "name": "simulate", "input": {}}),
        ),
        block_stop(2),
        block_start(3, json!({"type": "redacted_thinking", "data": "xyz"})),
        block_stop(3),
        block_start(4, fallback.clone()),
        block_stop(4),
        block_start(
            5,
            json!({"type": "thinking", "thinking": "b", "signature": "s2"}),
        ),
        block_stop(5),
        block_start(
            6,
            json!({"type": "tool_use", "id": "toolu_new", "name": "get_entity", "input": {}}),
        ),
        delta(
            6,
            json!({"type": "input_json_delta", "partial_json": "{\"id\": \"hero\"}"}),
        ),
        block_stop(6),
    ];
    events.extend(message_end("tool_use"));
    let result = read(&sse(&events)).0.unwrap();
    assert_eq!(
        result.message["content"],
        json!([
            {"type": "text", "text": "Parcial"},
            fallback,
            {"type": "thinking", "thinking": "b", "signature": "s2"},
            {"type": "tool_use", "id": "toolu_new", "name": "get_entity", "input": {"id": "hero"}},
        ])
    );
    let ids: Vec<&str> = result.tool_calls.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["toolu_new"]);
}

#[test]
fn stream_without_message_stop_is_a_retryable_network_error() {
    let events = vec![
        message_start(),
        block_start(0, json!({"type": "text", "text": ""})),
        delta(0, json!({"type": "text_delta", "text": "Hola"})),
    ];
    let err = read(&sse(&events)).0.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Network);
    assert!(err.is_retryable());
    assert!(err.details().contains("stream ended early"));
    assert_eq!(err.provider, "Claude");
}

#[test]
fn error_event_mid_stream_is_overloaded() {
    let events = vec![
        message_start(),
        block_start(0, json!({"type": "text", "text": ""})),
        delta(0, json!({"type": "text_delta", "text": "Hola"})),
        (
            "error",
            json!({"type": "error", "error": {"type": "overloaded_error", "message": "Overloaded"}}),
        ),
    ];
    let err = read(&sse(&events)).0.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Overloaded);
    assert!(err.is_retryable());
}

#[test]
fn classify_maps_error_types() {
    let body = |t: &str, msg: &str| {
        json!({"type": "error", "error": {"type": t, "message": msg}}).to_string()
    };
    let cases = [
        (
            401,
            body("authentication_error", "invalid x-api-key"),
            ErrorKind::InvalidKey,
        ),
        (403, body("permission_error", "no"), ErrorKind::InvalidKey),
        (402, body("billing_error", "pay"), ErrorKind::NoCredit),
        (
            429,
            json!({"type": "error", "error": {"type": "rate_limit_error", "message": "cap",
                "details": {"error_code": "enforced_spend_limit_reached"}}})
            .to_string(),
            ErrorKind::NoCredit,
        ),
        (
            429,
            body("rate_limit_error", "slow down"),
            ErrorKind::RateLimited,
        ),
        (
            529,
            body("overloaded_error", "Overloaded"),
            ErrorKind::Overloaded,
        ),
        (500, body("api_error", "oops"), ErrorKind::Overloaded),
        (504, body("timeout_error", "late"), ErrorKind::Overloaded),
        (
            502,
            "<html>Bad Gateway</html>".to_string(),
            ErrorKind::Overloaded,
        ),
        (
            404,
            body("not_found_error", "model: x"),
            ErrorKind::ModelNotFound,
        ),
        (
            413,
            body("request_too_large", "big"),
            ErrorKind::ContextTooLong,
        ),
        (
            400,
            body(
                "invalid_request_error",
                "prompt is too long: 1000001 tokens > 1000000",
            ),
            ErrorKind::ContextTooLong,
        ),
        (
            400,
            body("invalid_request_error", "bad field"),
            ErrorKind::Other,
        ),
        (418, "not json".to_string(), ErrorKind::Other),
    ];
    for (status, body, kind) in cases {
        let err = anthropic::classify(status, &body, "Claude");
        assert_eq!(err.kind, kind, "status {status} body {body}");
        assert_eq!(err.status, Some(status));
        assert_eq!(err.provider, "Claude");
        assert!(err.details().contains(&status.to_string()));
    }
}

#[test]
fn push_user_text_keeps_roles_alternating() {
    let tool_result = json!({"type": "tool_result", "tool_use_id": "toolu_1",
        "content": [{"type": "text", "text": "ok"}], "is_error": false});
    let mut h = vec![
        json!({"role": "user", "content": [{"type": "text", "text": "hola"}]}),
        json!({"role": "assistant", "content": [{"type": "tool_use", "id": "toolu_1",
            "name": "simulate", "input": {}}]}),
        json!({"role": "user", "content": [tool_result.clone()]}),
    ];
    anthropic::push_user_text(&mut h, "ahora más rápido");
    assert_eq!(h.len(), 3);
    assert_eq!(
        h[2],
        json!({"role": "user", "content": [tool_result,
            {"type": "text", "text": "ahora más rápido"}]})
    );

    let mut h = vec![
        json!({"role": "user", "content": [{"type": "text", "text": "hola"}]}),
        json!({"role": "assistant", "content": [{"type": "text", "text": "¡Hola!"}]}),
    ];
    anthropic::push_user_text(&mut h, "otra cosa");
    assert_eq!(
        h[2],
        json!({"role": "user", "content": [{"type": "text", "text": "otra cosa"}]})
    );

    let mut h = Vec::new();
    anthropic::push_user_text(&mut h, "primera");
    assert_eq!(
        h,
        vec![json!({"role": "user", "content": [{"type": "text", "text": "primera"}]})]
    );
}

#[test]
fn tool_results_carry_images_and_errors() {
    let msg = anthropic::tool_results(&[
        (
            "toolu_1".to_string(),
            ToolOutcome {
                text: "ok".into(),
                image_png: None,
                is_error: false,
            },
        ),
        (
            "toolu_2".to_string(),
            ToolOutcome {
                text: "patch error: unknown entity".into(),
                image_png: None,
                is_error: true,
            },
        ),
        (
            "toolu_3".to_string(),
            ToolOutcome {
                text: "Captura de la vista".into(),
                image_png: Some(vec![1, 2, 3]),
                is_error: false,
            },
        ),
    ]);
    assert_eq!(
        msg,
        json!({"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "toolu_1",
                "content": [{"type": "text", "text": "ok"}], "is_error": false},
            {"type": "tool_result", "tool_use_id": "toolu_2",
                "content": [{"type": "text", "text": "patch error: unknown entity"}],
                "is_error": true},
            {"type": "tool_result", "tool_use_id": "toolu_3", "content": [
                {"type": "text", "text": "Captura de la vista"},
                {"type": "image", "source": {"type": "base64", "media_type": "image/png",
                    "data": "AQID"}}],
                "is_error": false},
        ]})
    );
}

#[test]
fn list_models_follows_pages() {
    let server = FakeServer::start(vec![
        FakeResponse::json(
            200,
            &json!({"data": [{"id": "claude-opus-5-5", "type": "model"},
                {"id": "claude-sonnet-5-5", "type": "model"}],
                "has_more": true, "first_id": "claude-opus-5-5", "last_id": "claude-sonnet-5-5"})
            .to_string(),
        ),
        FakeResponse::json(
            200,
            &json!({"data": [{"id": "claude-haiku-5-5", "type": "model"}], "has_more": false,
                "first_id": "claude-haiku-5-5", "last_id": "claude-haiku-5-5"})
            .to_string(),
        ),
    ]);
    let models =
        anthropic::list_models(&http_agent(), &server.base_url(), "test-key", "Claude").unwrap();
    assert_eq!(
        models,
        ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"]
    );
    let reqs = server.requests();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[0].method, "GET");
    assert_eq!(reqs[0].path, "/v1/models?limit=100");
    assert_eq!(
        reqs[1].path,
        "/v1/models?limit=100&after_id=claude-sonnet-5-5"
    );
    assert_eq!(reqs[0].header("x-api-key"), Some("test-key"));
    assert_eq!(reqs[0].header("anthropic-version"), Some("2026-10-21"));
}

#[test]
fn list_models_with_a_bad_key_is_invalid_key_without_the_key() {
    let server = FakeServer::start(vec![FakeResponse::json(
        401,
        r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key: sk-bad"}}"#,
    )]);
    let err =
        anthropic::list_models(&http_agent(), &server.base_url(), "sk-bad", "Claude").unwrap_err();
    assert_eq!(err.kind, ErrorKind::InvalidKey);
    assert!(!err.details().contains("sk-bad"));
}
