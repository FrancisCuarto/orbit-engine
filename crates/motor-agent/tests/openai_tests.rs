use motor_agent::openai;
use motor_agent::testing::{FakeResponse, FakeServer};
use motor_agent::{
    http_agent, AgentError, ErrorKind, SseReader, StreamDelta, StreamResult, ToolCall, ToolOutcome,
};
use motor_tools::{tool_defs, ToolSet};
use serde_json::{json, Value};

/// An SSE body of `data:` chunks, each a JSON value, then `[DONE]` when `done`.
fn sse(chunks: &[Value], done: bool) -> String {
    let mut body: String = chunks.iter().map(|c| format!("data: {c}\n\n")).collect();
    if done {
        body.push_str("data: [DONE]\n\n");
    }
    body
}

fn delta(delta: Value) -> Value {
    json!({"id": "c1", "object": "chat.completion.chunk",
        "choices": [{"index": 0, "delta": delta, "finish_reason": null}]})
}

fn finish(reason: &str) -> Value {
    json!({"id": "c1", "choices": [{"index": 0, "delta": {}, "finish_reason": reason}]})
}

fn read(body: &str) -> (Result<StreamResult, AgentError>, Vec<StreamDelta>) {
    let mut deltas = Vec::new();
    let result = openai::read_stream(SseReader::new(body.as_bytes()), "ChatGPT", &mut |d| {
        deltas.push(d)
    });
    (result, deltas)
}

fn outcome(text: &str, image: Option<Vec<u8>>, is_error: bool) -> ToolOutcome {
    ToolOutcome {
        text: text.into(),
        image_png: image,
        is_error,
    }
}

#[test]
fn request_puts_system_first_and_declares_functions() {
    let tools = tool_defs(ToolSet::Assistant { images: true });
    let history = vec![json!({"role": "user", "content": "Agrega un enemigo"})];
    let (headers, body) = openai::request("gpt-5", "Eres el asistente.", &tools, &history);

    assert!(headers
        .iter()
        .any(|(k, v)| k == "content-type" && v == "application/json"));
    let mut keys: Vec<&str> = body
        .as_object()
        .unwrap()
        .keys()
        .map(|k| k.as_str())
        .collect();
    keys.sort();
    assert_eq!(keys, ["messages", "model", "stream", "tools"]);
    assert_eq!(body["model"], "gpt-5");
    assert_eq!(body["stream"], true);
    assert_eq!(
        body["messages"],
        json!([
            {"role": "system", "content": "Eres el asistente."},
            {"role": "user", "content": "Agrega un enemigo"},
        ])
    );
    let declared = body["tools"].as_array().unwrap();
    assert_eq!(declared.len(), tools.len());
    for (decl, def) in declared.iter().zip(&tools) {
        assert_eq!(
            decl,
            &json!({"type": "function", "function": {"name": def.name,
                "description": def.description, "parameters": def.input_schema}})
        );
    }
}

#[test]
fn no_key_sends_no_authorization_header() {
    let (headers, _) = openai::request("llama3.2", "S", &[], &[]);
    assert!(!headers
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("authorization")));
    assert_eq!(openai::key_header(None), None);
    assert_eq!(openai::key_header(Some("")), None);
    assert_eq!(openai::key_header(Some("   ")), None);
    assert_eq!(
        openai::key_header(Some("sk-1")),
        Some(("authorization".to_string(), "Bearer sk-1".to_string()))
    );
}

#[test]
fn stream_merges_tool_call_fragments_and_keeps_unknown_fields() {
    let body = sse(
        &[
            delta(json!({"role": "assistant", "content": "Voy "})),
            delta(json!({"content": "a mover al héroe."})),
            delta(
                json!({"tool_calls": [{"index": 0, "id": "call_1", "type": "function",
                "function": {"name": "apply_patch", "arguments": ""},
                "extra_content": {"google": {"thought_signature": "sig-1"}}}]}),
            ),
            delta(
                json!({"tool_calls": [{"index": 0, "function": {"arguments": "{\"patch_str\":"}}]}),
            ),
            delta(json!({"tool_calls": [{"index": 0, "id": "",
                "function": {"arguments": " \"move hero 1,0\"}"}}]})),
            finish("tool_calls"),
        ],
        true,
    );
    let (result, deltas) = read(&body);
    let result = result.unwrap();
    assert_eq!(
        result.message,
        json!({"role": "assistant", "content": "Voy a mover al héroe.", "tool_calls": [
            {"id": "call_1", "type": "function",
                "function": {"name": "apply_patch",
                    "arguments": "{\"patch_str\": \"move hero 1,0\"}"},
                "extra_content": {"google": {"thought_signature": "sig-1"}}},
        ]})
    );
    assert_eq!(
        deltas,
        vec![
            StreamDelta::Text("Voy ".into()),
            StreamDelta::Text("a mover al héroe.".into()),
        ]
    );
    assert_eq!(result.stop_reason, "tool_calls");
    assert_eq!(
        result.tool_calls,
        vec![ToolCall {
            id: "call_1".into(),
            name: "apply_patch".into(),
            input: Ok(json!({"patch_str": "move hero 1,0"})),
        }]
    );
}

#[test]
fn tool_call_without_index_uses_call_order() {
    let body = sse(
        &[
            json!({"choices": [{"index": 0, "delta": {"role": "assistant", "tool_calls": [
            {"id": "a", "type": "function",
                "function": {"name": "get_entity", "arguments": "{\"id\":\"hero\"}"}},
            {"id": "b", "type": "function", "function": {"name": "simulate", "arguments": "{}"}},
            {"function": {"name": "get_feedback", "arguments": ""}},
        ]}, "finish_reason": "tool_calls"}]}),
        ],
        true,
    );
    let result = read(&body).0.unwrap();
    let calls: Vec<(&str, &str)> = result
        .tool_calls
        .iter()
        .map(|c| (c.id.as_str(), c.name.as_str()))
        .collect();
    assert_eq!(
        calls,
        [
            ("a", "get_entity"),
            ("b", "simulate"),
            ("call_2", "get_feedback")
        ]
    );
    assert_eq!(result.tool_calls[2].input, Ok(json!({})));
    // The echoed message carries the same ids, so tool results can answer them.
    let echoed = &result.message["tool_calls"];
    assert_eq!(echoed[2]["id"], "call_2");
    assert_eq!(echoed[2]["type"], "function");
    assert_eq!(echoed[2]["function"]["arguments"], "{}");
    assert_eq!(result.message["content"], Value::Null);
}

#[test]
fn invalid_arguments_are_kept_raw() {
    let body = sse(
        &[
            delta(
                json!({"tool_calls": [{"index": 0, "id": "x", "type": "function",
                "function": {"name": "simulate", "arguments": "{\"ticks\": "}}]}),
            ),
            finish("tool_calls"),
        ],
        true,
    );
    let result = read(&body).0.unwrap();
    assert_eq!(result.tool_calls[0].input, Err("{\"ticks\": ".to_string()));
}

#[test]
fn reasoning_is_progress_not_history() {
    let body = sse(
        &[
            delta(json!({"role": "assistant", "reasoning_content": "Pienso…"})),
            delta(json!({"reasoning": "más"})),
            delta(json!({"content": "Hola"})),
            finish("stop"),
        ],
        true,
    );
    let (result, deltas) = read(&body);
    let result = result.unwrap();
    assert_eq!(
        deltas,
        vec![
            StreamDelta::Progress("Pienso…".into()),
            StreamDelta::Progress("más".into()),
            StreamDelta::Text("Hola".into()),
        ]
    );
    assert_eq!(
        result.message,
        json!({"role": "assistant", "content": "Hola"})
    );
    assert_eq!(result.stop_reason, "stop");
    assert!(result.tool_calls.is_empty());
}

#[test]
fn stream_end_rules() {
    // A finish reason without [DONE] is a complete reply.
    let result = read(&sse(
        &[delta(json!({"content": "Hola"})), finish("stop")],
        false,
    ))
    .0;
    assert_eq!(result.unwrap().stop_reason, "stop");

    // Neither [DONE] nor a finish reason: the connection dropped.
    let err = read(&sse(&[delta(json!({"content": "Ho"}))], false))
        .0
        .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Network);
    assert!(err.is_retryable());

    // An error object inside the stream.
    let err = read(&sse(
        &[json!({"error": {"message": "The server is overloaded", "code": 503}})],
        false,
    ))
    .0
    .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Overloaded);
}

#[test]
fn images_follow_tool_messages_as_a_user_message() {
    let messages = openai::tool_results(&[
        ("call_1".to_string(), outcome("ok", None, false)),
        (
            "call_2".to_string(),
            outcome("Captura lista", Some(vec![1, 2, 3]), false),
        ),
        (
            "call_3".to_string(),
            outcome("patch error: unknown entity", None, true),
        ),
    ]);
    assert_eq!(
        messages,
        vec![
            json!({"role": "tool", "tool_call_id": "call_1", "content": "ok"}),
            json!({"role": "tool", "tool_call_id": "call_2", "content": "Captura lista"}),
            json!({"role": "tool", "tool_call_id": "call_3",
                "content": "Error: patch error: unknown entity"}),
            json!({"role": "user", "content": [
                {"type": "text", "text": "Capture of the view requested with capture_frame."},
                {"type": "image_url", "image_url": {"url": "data:image/png;base64,AQID"}},
            ]}),
        ]
    );
    let without_images = openai::tool_results(&[("c".to_string(), outcome("", None, false))]);
    assert_eq!(
        without_images,
        vec![json!({"role": "tool", "tool_call_id": "c", "content": "(no output)"})]
    );
}

#[test]
fn push_user_text_merges_into_a_trailing_user_message() {
    let mut h = vec![json!({"role": "tool", "tool_call_id": "c", "content": "ok"})];
    openai::push_user_text(&mut h, "sigue");
    assert_eq!(h[1], json!({"role": "user", "content": "sigue"}));

    openai::push_user_text(&mut h, "y más rápido");
    assert_eq!(h.len(), 2);
    assert_eq!(
        h[1],
        json!({"role": "user", "content": "sigue\n\ny más rápido"})
    );

    let mut h = vec![json!({"role": "user", "content": [{"type": "text", "text": "a"}]})];
    openai::push_user_text(&mut h, "b");
    assert_eq!(
        h,
        vec![
            json!({"role": "user", "content": [{"type": "text", "text": "a"},
            {"type": "text", "text": "b"}]})
        ]
    );
}

#[test]
fn classify_cases() {
    let cases = [
        (
            400,
            json!({"error": {"message": "registry.ollama.ai/library/gemma:2b does not support tools",
                "type": "api_error"}}),
            ErrorKind::NoToolSupport,
        ),
        (
            429,
            json!({"error": {"message": "You exceeded your current quota",
                "type": "insufficient_quota", "code": "insufficient_quota"}}),
            ErrorKind::NoCredit,
        ),
        (
            401,
            json!({"error": {"message": "Incorrect API key provided: sk-****",
                "type": "invalid_request_error", "code": "invalid_api_key"}}),
            ErrorKind::InvalidKey,
        ),
        (
            400,
            json!([{"error": {"code": 400,
                "message": "API key not valid. Please pass a valid API key.",
                "status": "INVALID_ARGUMENT"}}]),
            ErrorKind::InvalidKey,
        ),
        (
            402,
            json!({"error": {"message": "Insufficient credits", "code": 402}}),
            ErrorKind::NoCredit,
        ),
        (
            429,
            json!({"error": {"message": "Rate limit reached", "type": "requests"}}),
            ErrorKind::RateLimited,
        ),
        (503, json!("Service Unavailable"), ErrorKind::Overloaded),
        (
            404,
            json!({"error": {"message": "The model `gpt-9` does not exist",
                "code": "model_not_found"}}),
            ErrorKind::ModelNotFound,
        ),
        (
            400,
            json!({"error": {"message": "This model's maximum context length is 128000 tokens.",
                "code": "context_length_exceeded"}}),
            ErrorKind::ContextTooLong,
        ),
        (
            400,
            json!({"error": {"message": "Invalid value for 'temperature'"}}),
            ErrorKind::Other,
        ),
    ];
    for (status, body, kind) in cases {
        let body = body.to_string();
        let err = openai::classify(status, &body, "ChatGPT");
        assert_eq!(err.kind, kind, "status {status} body {body}");
        assert_eq!(err.status, Some(status));
    }
}

#[test]
fn list_models_reads_ids_with_and_without_a_key() {
    let server = FakeServer::start(vec![
        FakeResponse::json(
            200,
            &json!({"object": "list", "data": [
                {"id": "llama3.2:latest", "object": "model"},
                {"id": "models/gemini-2.5-flash", "object": "model"},
            ]})
            .to_string(),
        ),
        FakeResponse::json(
            200,
            &json!({"object": "list", "data": [{"id": "gpt-5"}]}).to_string(),
        ),
    ]);
    let local = openai::list_models(
        &http_agent(),
        &format!("{}/v1/", server.base_url()),
        None,
        "Ollama",
    )
    .unwrap();
    assert_eq!(local, ["llama3.2:latest", "gemini-2.5-flash"]);
    let cloud = openai::list_models(&http_agent(), &server.base_url(), Some("sk-1"), "X").unwrap();
    assert_eq!(cloud, ["gpt-5"]);

    let reqs = server.requests();
    assert_eq!(reqs[0].path, "/v1/models");
    assert_eq!(reqs[0].header("authorization"), None);
    assert_eq!(reqs[1].path, "/models");
    assert_eq!(reqs[1].header("authorization"), Some("Bearer sk-1"));
}
