use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use motor_agent::testing::{FakeResponse, FakeServer};
use motor_agent::{
    run_turn, AgentEvent, Endpoint, ErrorKind, Profile, ProviderKind, RetryPolicy, ToolHost,
    ToolOutcome, Turn, TurnEnd, MAX_TOOL_CALLS,
};
use motor_core::{parse_dsl, World};
use motor_tools::{tool_defs, ToolDef, ToolSet};
use serde_json::{json, Value};

const KEY: &str = "sk-test-key-123";
const SCENE: &str = "scene t mode=2d\ne hero @rect(1,1) at(0,0)\n";

/// Runs the real game tools on a real world.
struct WorldHost {
    world: World,
    calls: Vec<String>,
    /// Set when the first tool runs, like a person pressing Detener mid-reply.
    cancel_on_call: Option<Arc<AtomicBool>>,
}

impl WorldHost {
    fn new() -> Self {
        Self {
            world: parse_dsl(SCENE).unwrap(),
            calls: Vec::new(),
            cancel_on_call: None,
        }
    }

    fn has(&self, id: &str) -> bool {
        motor_tools::get_entity(&self.world, &json!({"id": id})).is_ok()
    }
}

impl ToolHost for WorldHost {
    fn call(&mut self, name: &str, input: &Value) -> ToolOutcome {
        self.calls.push(name.to_string());
        if let Some(flag) = &self.cancel_on_call {
            flag.store(true, Ordering::SeqCst);
        }
        let result = match name {
            "apply_patch" => motor_tools::apply_patch(&mut self.world, input, "elementos.dsl"),
            "get_entity" => motor_tools::get_entity(&self.world, input),
            other => Err(format!("unknown tool {other}")),
        };
        match result {
            Ok(text) => ToolOutcome {
                text,
                image_png: None,
                is_error: false,
            },
            Err(text) => ToolOutcome {
                text,
                image_png: None,
                is_error: true,
            },
        }
    }
}

enum Block<'a> {
    Text(&'a str),
    /// id, name, raw input JSON as the model streams it.
    Tool(&'a str, &'a str, &'a str),
}

/// A complete Messages stream with these blocks and stop reason.
fn claude(blocks: &[Block], stop: &str) -> FakeResponse {
    let mut events: Vec<(String, String)> = vec![(
        "message_start".into(),
        json!({"type": "message_start", "message": {"id": "m", "type": "message",
            "role": "assistant", "content": [], "model": "claude-opus-5-5"}})
        .to_string(),
    )];
    for (i, block) in blocks.iter().enumerate() {
        let (start, delta) = match block {
            Block::Text(t) => (
                json!({"type": "text", "text": ""}),
                json!({"type": "text_delta", "text": t}),
            ),
            Block::Tool(id, name, raw) => (
                json!({"type": "tool_use", "id": id, "name": name, "input": {}}),
                json!({"type": "input_json_delta", "partial_json": raw}),
            ),
        };
        events.push((
            "content_block_start".into(),
            json!({"type": "content_block_start", "index": i, "content_block": start}).to_string(),
        ));
        events.push((
            "content_block_delta".into(),
            json!({"type": "content_block_delta", "index": i, "delta": delta}).to_string(),
        ));
        events.push((
            "content_block_stop".into(),
            json!({"type": "content_block_stop", "index": i}).to_string(),
        ));
    }
    events.push((
        "message_delta".into(),
        json!({"type": "message_delta", "delta": {"stop_reason": stop}}).to_string(),
    ));
    events.push((
        "message_stop".into(),
        json!({"type": "message_stop"}).to_string(),
    ));
    let refs: Vec<(&str, &str)> = events
        .iter()
        .map(|(e, d)| (e.as_str(), d.as_str()))
        .collect();
    FakeResponse::sse(&refs)
}

/// A Chat Completions stream: optional text, optional tool calls `(id, name, arguments)`.
fn chatgpt(text: &str, calls: &[(&str, &str, &str)], finish: &str) -> FakeResponse {
    let mut chunks = Vec::new();
    if !text.is_empty() {
        chunks.push(json!({"choices": [{"index": 0, "delta": {"content": text}}]}));
    }
    for (i, (id, name, args)) in calls.iter().enumerate() {
        chunks.push(
            json!({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": i,
            "id": id, "type": "function", "function": {"name": name, "arguments": args}}]}}]}),
        );
    }
    chunks.push(json!({"choices": [{"index": 0, "delta": {}, "finish_reason": finish}]}));
    let data: Vec<String> = chunks.iter().map(|c| c.to_string()).collect();
    let mut refs: Vec<(&str, &str)> = data.iter().map(|d| ("", d.as_str())).collect();
    refs.push(("", "[DONE]"));
    FakeResponse::sse(&refs)
}

fn endpoint(kind: ProviderKind, base_url: String) -> Endpoint {
    Endpoint {
        kind,
        provider: "Claude".into(),
        base_url,
        model: "claude-opus-5-5".into(),
        key: Some(KEY.into()),
    }
}

fn fast_retries() -> RetryPolicy {
    RetryPolicy {
        max_retries: 4,
        base: Duration::from_millis(10),
        cap: Duration::from_millis(40),
    }
}

fn tools() -> Vec<ToolDef> {
    tool_defs(ToolSet::Assistant { images: false })
}

fn first_message(kind: &ProviderKind) -> Vec<Value> {
    match kind {
        ProviderKind::Anthropic => {
            vec![
                json!({"role": "user", "content": [{"type": "text", "text": "Agrega un enemigo"}]}),
            ]
        }
        ProviderKind::OpenAi => vec![json!({"role": "user", "content": "Agrega un enemigo"})],
    }
}

/// Runs one reply and returns how it ended, the profile that worked, and every event.
fn run(
    ep: &Endpoint,
    host: &mut WorldHost,
    profile: Profile,
    retry: RetryPolicy,
    cancel: &AtomicBool,
) -> (TurnEnd, Profile, Vec<AgentEvent>) {
    let tools = tools();
    let turn = Turn {
        endpoint: ep,
        system: "Eres el asistente de Orbit Engine.",
        tools: &tools,
        history: first_message(&ep.kind),
        profile,
        retry,
    };
    let mut events = Vec::new();
    let (end, profile) = run_turn(turn, host, &mut |e| events.push(e), cancel);
    (end, profile, events)
}

fn committed(events: &[AgentEvent]) -> Vec<Vec<Value>> {
    events
        .iter()
        .filter_map(|e| match e {
            AgentEvent::Committed(messages) => Some(messages.clone()),
            _ => None,
        })
        .collect()
}

fn body(server: &FakeServer, i: usize) -> Value {
    serde_json::from_str(&server.requests()[i].body).unwrap()
}

#[test]
fn anthropic_turn_applies_a_patch_and_finishes() {
    let server = FakeServer::start(vec![
        claude(
            &[
                Block::Text("Agrego un enemigo."),
                Block::Tool(
                    "toolu_1",
                    "apply_patch",
                    r#"{"patch_str": "e enemy @rect(1,1) at(3,0)"}"#,
                ),
            ],
            "tool_use",
        ),
        claude(&[Block::Text("Listo.")], "end_turn"),
    ]);
    let ep = endpoint(ProviderKind::Anthropic, server.base_url());
    let mut host = WorldHost::new();
    let (end, profile, events) = run(
        &ep,
        &mut host,
        Profile::Full,
        fast_retries(),
        &AtomicBool::new(false),
    );

    assert!(matches!(end, TurnEnd::Done), "{end:?}");
    assert_eq!(profile, Profile::Full);
    assert!(host.has("enemy"));
    assert_eq!(host.calls, ["apply_patch"]);
    let rounds = committed(&events);
    assert_eq!(rounds.len(), 2);
    assert_eq!(rounds[0].len(), 2);
    assert_eq!(rounds[0][0]["content"][1]["type"], "tool_use");
    assert_eq!(rounds[0][1]["content"][0]["tool_use_id"], "toolu_1");
    assert_eq!(
        rounds[1],
        vec![json!({"role": "assistant",
        "content": [{"type": "text", "text": "Listo."}]})]
    );
    assert!(events.iter().any(|e| matches!(e,
        AgentEvent::ToolUsed { name, outcome, .. } if name == "apply_patch" && !outcome.is_error)));

    let second = body(&server, 1);
    let last = second["messages"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(last["role"], "user");
    assert_eq!(last["content"][0]["type"], "tool_result");
    assert_eq!(last["content"][0]["tool_use_id"], "toolu_1");
    assert_eq!(last["content"][0]["is_error"], false);
    assert_eq!(server.requests()[0].header("x-api-key"), Some(KEY));
    assert_eq!(server.requests()[0].path, "/v1/messages");
}

#[test]
fn openai_turn_applies_a_patch_and_finishes() {
    let server = FakeServer::start(vec![
        chatgpt(
            "",
            &[(
                "call_1",
                "apply_patch",
                r#"{"patch_str": "e enemy @rect(1,1) at(3,0)"}"#,
            )],
            "tool_calls",
        ),
        chatgpt("Listo.", &[], "stop"),
    ]);
    let ep = endpoint(ProviderKind::OpenAi, format!("{}/v1", server.base_url()));
    let mut host = WorldHost::new();
    let (end, _, events) = run(
        &ep,
        &mut host,
        Profile::Full,
        fast_retries(),
        &AtomicBool::new(false),
    );

    assert!(matches!(end, TurnEnd::Done), "{end:?}");
    assert!(host.has("enemy"));
    let rounds = committed(&events);
    assert_eq!(rounds.len(), 2);
    assert_eq!(
        rounds[0][1],
        json!({"role": "tool", "tool_call_id": "call_1",
            "content": rounds[0][1]["content"].clone()})
    );
    assert_eq!(
        rounds[1],
        vec![json!({"role": "assistant", "content": "Listo."})]
    );

    let second = body(&server, 1);
    let messages = second["messages"].as_array().unwrap();
    assert_eq!(messages[0]["role"], "system");
    assert_eq!(messages.last().unwrap()["role"], "tool");
    assert_eq!(server.requests()[0].path, "/v1/chat/completions");
    assert_eq!(
        server.requests()[0].header("authorization"),
        Some(format!("Bearer {KEY}").as_str())
    );
}

#[test]
fn retries_on_overload_then_succeeds_and_resets_partial_text() {
    let mut cut = claude(&[Block::Text("Hola parc")], "end_turn");
    cut.chunks.truncate(5); // message_start + the text block, no message_stop
    cut.drop_early = true;
    let server = FakeServer::start(vec![
        cut,
        claude(&[Block::Text("Hola completo")], "end_turn"),
    ]);
    let ep = endpoint(ProviderKind::Anthropic, server.base_url());
    let mut host = WorldHost::new();
    let (end, _, events) = run(
        &ep,
        &mut host,
        Profile::Full,
        fast_retries(),
        &AtomicBool::new(false),
    );

    assert!(matches!(end, TurnEnd::Done), "{end:?}");
    assert_eq!(server.requests().len(), 2);
    let partial = events
        .iter()
        .position(|e| matches!(e, AgentEvent::Text(t) if t == "Hola parc"))
        .expect("partial text shown");
    let reset = events
        .iter()
        .position(|e| matches!(e, AgentEvent::AttemptReset))
        .expect("reset");
    assert!(partial < reset);
    assert!(events.iter().any(|e| matches!(e,
        AgentEvent::Retrying { error, .. } if error.kind == ErrorKind::Network)));
    let rounds = committed(&events);
    assert_eq!(rounds.len(), 1);
    assert_eq!(rounds[0][0]["content"][0]["text"], "Hola completo");
    assert!(!rounds[0][0].to_string().contains("parc"));
}

#[test]
fn stops_after_forty_tool_calls() {
    let ids: Vec<String> = (0..=MAX_TOOL_CALLS).map(|i| format!("toolu_{i}")).collect();
    let responses = ids
        .iter()
        .map(|id| {
            claude(
                &[Block::Tool(id, "get_entity", r#"{"id": "hero"}"#)],
                "tool_use",
            )
        })
        .collect();
    let server = FakeServer::start(responses);
    let ep = endpoint(ProviderKind::Anthropic, server.base_url());
    let mut host = WorldHost::new();
    let (end, _, events) = run(
        &ep,
        &mut host,
        Profile::Full,
        fast_retries(),
        &AtomicBool::new(false),
    );

    assert!(matches!(end, TurnEnd::StepLimit), "{end:?}");
    assert_eq!(MAX_TOOL_CALLS, 40);
    assert_eq!(host.calls.len(), 40);
    assert_eq!(server.requests().len(), 41);
    let rounds = committed(&events);
    assert_eq!(rounds.len(), 41);
    for round in &rounds {
        let call_id = &round[0]["content"][0]["id"];
        assert_eq!(&round[1]["content"][0]["tool_use_id"], call_id);
    }
    let last = &rounds[40][1]["content"][0];
    assert_eq!(last["is_error"], true);
    assert_eq!(
        last["content"][0]["text"],
        "Stopped: too many steps in a row"
    );
}

#[test]
fn refusal_runs_no_tools() {
    let server = FakeServer::start(vec![claude(
        &[Block::Tool(
            "toolu_1",
            "apply_patch",
            r#"{"patch_str": "e enemy @rect(1,1) at(3,0)"}"#,
        )],
        "refusal",
    )]);
    let ep = endpoint(ProviderKind::Anthropic, server.base_url());
    let mut host = WorldHost::new();
    let (end, _, events) = run(
        &ep,
        &mut host,
        Profile::Full,
        fast_retries(),
        &AtomicBool::new(false),
    );
    assert!(matches!(end, TurnEnd::Refused), "{end:?}");
    assert!(host.calls.is_empty());
    assert!(committed(&events).is_empty());

    let server = FakeServer::start(vec![chatgpt("", &[], "content_filter")]);
    let ep = endpoint(ProviderKind::OpenAi, server.base_url());
    let (end, _, _) = run(
        &ep,
        &mut host,
        Profile::Full,
        fast_retries(),
        &AtomicBool::new(false),
    );
    assert!(matches!(end, TurnEnd::Refused), "{end:?}");
}

#[test]
fn truncated_tool_calls_fail_without_running_them() {
    let server = FakeServer::start(vec![claude(
        &[Block::Tool(
            "toolu_1",
            "apply_patch",
            r#"{"patch_str": "e en"#,
        )],
        "max_tokens",
    )]);
    let ep = endpoint(ProviderKind::Anthropic, server.base_url());
    let mut host = WorldHost::new();
    let (end, _, events) = run(
        &ep,
        &mut host,
        Profile::Full,
        fast_retries(),
        &AtomicBool::new(false),
    );
    assert!(
        matches!(&end, TurnEnd::Failed(e) if e.kind == ErrorKind::Truncated),
        "{end:?}"
    );
    assert!(host.calls.is_empty());
    assert!(committed(&events).is_empty());
}

#[test]
fn invalid_tool_input_returns_an_error_result() {
    let server = FakeServer::start(vec![
        claude(
            &[
                Block::Tool("toolu_1", "apply_patch", r#"{"patch_"#),
                Block::Tool("toolu_2", "apply_patch", "{}"),
            ],
            "tool_use",
        ),
        claude(&[Block::Text("Perdón, reintento luego.")], "end_turn"),
    ]);
    let ep = endpoint(ProviderKind::Anthropic, server.base_url());
    let mut host = WorldHost::new();
    let before = motor_core::serialize_dsl(&host.world);
    let (end, _, events) = run(
        &ep,
        &mut host,
        Profile::Full,
        fast_retries(),
        &AtomicBool::new(false),
    );

    assert!(matches!(end, TurnEnd::Done), "{end:?}");
    assert_eq!(
        host.calls,
        ["apply_patch"],
        "invalid JSON never reaches the host"
    );
    assert_eq!(motor_core::serialize_dsl(&host.world), before);
    let results = &committed(&events)[0][1]["content"];
    assert_eq!(results[0]["tool_use_id"], "toolu_1");
    assert_eq!(results[0]["is_error"], true);
    assert!(results[0]["content"][0]["text"]
        .as_str()
        .unwrap()
        .starts_with("INVALID_INPUT: "));
    assert_eq!(results[1]["tool_use_id"], "toolu_2");
    assert_eq!(results[1]["is_error"], true);
    assert!(results[1]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("patch_str"));
}

#[test]
fn cancel_during_retry_wait_ends_quickly() {
    let server = FakeServer::start(vec![FakeResponse::json(
        529,
        r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#,
    )
    .with_header("retry-after", "30")]);
    let ep = endpoint(ProviderKind::Anthropic, server.base_url());
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        flag.store(true, Ordering::SeqCst);
    });
    let mut host = WorldHost::new();
    let started = Instant::now();
    let (end, _, events) = run(
        &ep,
        &mut host,
        Profile::Full,
        RetryPolicy::default(),
        &cancel,
    );

    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
    assert!(matches!(end, TurnEnd::Cancelled), "{end:?}");
    assert!(committed(&events).is_empty());
    assert!(events.iter().any(|e| matches!(e,
        AgentEvent::Retrying { wait, error } if *wait == Duration::from_secs(30)
            && error.kind == ErrorKind::Overloaded)));
}

#[test]
fn cancel_while_running_tools_answers_every_call() {
    let server = FakeServer::start(vec![claude(
        &[
            Block::Tool("toolu_1", "get_entity", r#"{"id": "hero"}"#),
            Block::Tool("toolu_2", "get_entity", r#"{"id": "hero"}"#),
        ],
        "tool_use",
    )]);
    let ep = endpoint(ProviderKind::Anthropic, server.base_url());
    let cancel = Arc::new(AtomicBool::new(false));
    let mut host = WorldHost::new();
    host.cancel_on_call = Some(cancel.clone());
    let (end, _, events) = run(&ep, &mut host, Profile::Full, fast_retries(), &cancel);

    assert!(matches!(end, TurnEnd::Cancelled), "{end:?}");
    assert_eq!(host.calls.len(), 1);
    assert_eq!(server.requests().len(), 1);
    let rounds = committed(&events);
    assert_eq!(
        rounds.len(),
        1,
        "the round is kept so the history stays valid"
    );
    let results = &rounds[0][1]["content"];
    assert_eq!(results[0]["is_error"], false);
    assert_eq!(results[1]["is_error"], true);
    assert_eq!(results[1]["content"][0]["text"], "cancelled by the person");
}

#[test]
fn full_profile_400_falls_back_to_basic_once() {
    let bad_request = r#"{"type":"error","error":{"type":"invalid_request_error","message":"thinking: unknown field"}}"#;
    let server = FakeServer::start(vec![
        FakeResponse::json(400, bad_request),
        claude(&[Block::Text("Hola")], "end_turn"),
    ]);
    let ep = endpoint(ProviderKind::Anthropic, server.base_url());
    let mut host = WorldHost::new();
    let (end, profile, events) = run(
        &ep,
        &mut host,
        Profile::Full,
        fast_retries(),
        &AtomicBool::new(false),
    );
    assert!(matches!(end, TurnEnd::Done), "{end:?}");
    assert_eq!(profile, Profile::Basic);
    assert!(body(&server, 0).get("thinking").is_some());
    assert!(body(&server, 1).get("thinking").is_none());
    assert_eq!(server.requests()[1].header("anthropic-beta"), None);
    assert!(!events
        .iter()
        .any(|e| matches!(e, AgentEvent::Retrying { .. })));

    // Only once: a second 400 is a failure.
    let server = FakeServer::start(vec![
        FakeResponse::json(400, bad_request),
        FakeResponse::json(400, bad_request),
    ]);
    let ep = endpoint(ProviderKind::Anthropic, server.base_url());
    let (end, _, _) = run(
        &ep,
        &mut host,
        Profile::Full,
        fast_retries(),
        &AtomicBool::new(false),
    );
    assert!(
        matches!(&end, TurnEnd::Failed(e) if e.kind == ErrorKind::Other),
        "{end:?}"
    );
    assert_eq!(server.requests().len(), 2);
}

#[test]
fn invalid_key_fails_without_retry_and_without_leaking_key() {
    let server = FakeServer::start(vec![FakeResponse::json(
        401,
        &json!({"type": "error", "error": {"type": "authentication_error",
            "message": format!("invalid x-api-key: {KEY}")}})
        .to_string(),
    )]);
    let ep = endpoint(ProviderKind::Anthropic, server.base_url());
    let mut host = WorldHost::new();
    let (end, _, events) = run(
        &ep,
        &mut host,
        Profile::Full,
        fast_retries(),
        &AtomicBool::new(false),
    );
    let TurnEnd::Failed(err) = end else {
        panic!("expected a failure, got {end:?}");
    };
    assert_eq!(err.kind, ErrorKind::InvalidKey);
    assert!(!err.details().contains(KEY), "{}", err.details());
    assert!(!format!("{err:?}").contains(KEY));
    assert_eq!(server.requests().len(), 1);
    assert!(events.is_empty());
}

#[test]
fn insecure_address_is_refused_before_any_request() {
    let ep = endpoint(ProviderKind::OpenAi, "http://example.com/v1".into());
    let mut host = WorldHost::new();
    let (end, _, _) = run(
        &ep,
        &mut host,
        Profile::Full,
        fast_retries(),
        &AtomicBool::new(false),
    );
    assert!(
        matches!(&end, TurnEnd::Failed(e) if e.kind == ErrorKind::Other),
        "{end:?}"
    );
}
