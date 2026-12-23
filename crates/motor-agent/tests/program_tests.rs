//! Claude Code and Codex, played by a scripted program: every state and every error, without
//! an account, a key or the internet.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use motor_agent::testing::FakeProgram;
use motor_agent::{
    check_at, run_program_turn, sign_in_at, AgentEvent, ErrorKind, Lang, Program, ProgramState,
    ProgramTurn, ToolHost, ToolOutcome, TurnEnd, MAX_TOOL_CALLS,
};
use motor_tools::{tool_defs, ToolSet};
use serde_json::{json, Value};

const INIT: &str = r#"out {"type":"system","subtype":"init","session_id":"s1","tools":["mcp__orbit__get_dsl_slice"],"mcp_servers":[{"name":"orbit","status":"connected"}]}"#;

fn claude_text(words: &str) -> String {
    let event = json!({"type": "stream_event", "session_id": "s1", "parent_tool_use_id": null,
        "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": words}}});
    let stop = json!({"type": "stream_event", "session_id": "s1", "parent_tool_use_id": null,
        "event": {"type": "message_stop"}});
    format!("out {event}\nout {stop}")
}

fn claude_done() -> String {
    let done = json!({"type": "result", "subtype": "success", "is_error": false,
        "session_id": "s1", "result": "x", "stop_reason": "end_turn"});
    format!("out {done}")
}

fn claude_error(category: &str, words: &str) -> String {
    let said = json!({"type": "assistant", "session_id": "s1", "error": category,
        "message": {"content": [{"type": "text", "text": words}]}});
    let done = json!({"type": "result", "subtype": "success", "is_error": true, "result": words});
    format!("stdin\n{INIT}\nout {said}\nout {done}\nexit 1")
}

struct Host {
    calls: Vec<(String, Value)>,
}

impl ToolHost for Host {
    fn call(&mut self, name: &str, input: &Value) -> ToolOutcome {
        self.calls.push((name.to_string(), input.clone()));
        ToolOutcome {
            text: "scene t mode=2d".into(),
            image_png: Some(vec![1, 2, 3]),
            is_error: name == "fails",
        }
    }
}

struct Ran {
    end: TurnEnd,
    events: Vec<AgentEvent>,
    calls: Vec<(String, Value)>,
}

impl Ran {
    fn text(&self) -> String {
        let words = self.events.iter().filter_map(|e| match e {
            AgentEvent::Text(t) => Some(t.as_str()),
            _ => None,
        });
        words.collect()
    }

    fn session(&self) -> Option<&str> {
        self.events.iter().find_map(|e| match e {
            AgentEvent::Session(id) => Some(id.as_str()),
            _ => None,
        })
    }

    fn committed(&self) -> Vec<Value> {
        let all = self.events.iter().filter_map(|e| match e {
            AgentEvent::Committed(messages) => Some(messages.clone()),
            _ => None,
        });
        all.flatten().collect()
    }

    fn error(&self) -> &motor_agent::AgentError {
        match &self.end {
            TurnEnd::Failed(e) => e,
            other => panic!("expected an error, got {other:?}"),
        }
    }
}

fn turn(fake: &FakeProgram, program: Program, session: Option<&str>, history: &[Value]) -> Ran {
    let tools = tool_defs(ToolSet::Assistant { images: true });
    let mut host = Host { calls: vec![] };
    let mut events = Vec::new();
    let end = run_program_turn(
        ProgramTurn {
            program,
            exe: Some(fake.exe()),
            model: "",
            system: "Eres \"Orbit\".\nSegunda línea.",
            tools: &tools,
            history,
            session: session.map(str::to_string),
            dir: &fake.work_dir(),
        },
        &mut host,
        &mut |e| events.push(e),
        &AtomicBool::new(false),
    );
    Ran {
        end,
        events,
        calls: host.calls,
    }
}

fn hello() -> Vec<Value> {
    vec![json!({"role": "user", "content": "Hola"})]
}

fn talk() -> Vec<Value> {
    vec![
        json!({"role": "user", "content": "Agrega una moneda"}),
        json!({"role": "assistant", "content": "Listo."}),
        json!({"role": "user", "content": "Otra más"}),
    ]
}

// --- The state of each program ---------------------------------------------------------------

#[test]
fn each_state_has_its_own_answer() {
    let states = |program, version: &str, status: &str| {
        let fake = FakeProgram::new(&format!(
            "state-{program:?}-{}",
            version.len() + status.len()
        ))
        .script("version", version)
        .script("status", status);
        check_at(program, &fake.exe())
    };
    use Program::{ClaudeCode, Codex};
    let new = "out 2.1.354 (Claude Code)";

    let ready = states(
        ClaudeCode,
        new,
        r#"out {"loggedIn":true,"subscriptionType":"pro"}"#,
    );
    assert!(matches!(ready, ProgramState::Ready { plan: Some(p) } if p == "pro"));
    let key = states(
        ClaudeCode,
        new,
        r#"out {"loggedIn":true,"authMethod":"api_key"}"#,
    );
    assert!(matches!(key, ProgramState::Ready { plan: None }));
    let own = FakeProgram::new("state-own-settings")
        .script("version", new)
        .script(
            "status",
            r#"out {"loggedIn":true,"authMethod":"api_key_helper"}"#,
        )
        .script("restricted", "out {\"loggedIn\":false}\nexit 1");
    let own = check_at(ClaudeCode, &own.exe());
    assert!(matches!(own, ProgramState::OnlyInItsSettings), "{own:?}");
    // Signed in with the account as well: replies use the plan, whatever the settings say.
    let both = FakeProgram::new("state-both")
        .script("version", new)
        .script(
            "status",
            r#"out {"loggedIn":true,"authMethod":"api_key_helper"}"#,
        )
        .script(
            "restricted",
            r#"out {"loggedIn":true,"subscriptionType":"pro"}"#,
        );
    let both = check_at(ClaudeCode, &both.exe());
    assert!(
        matches!(&both, ProgramState::Ready { plan: Some(p) } if p == "pro"),
        "{both:?}"
    );
    let out = states(ClaudeCode, new, "out {\"loggedIn\":false}\nexit 1");
    assert!(matches!(out, ProgramState::SignedOut));
    let old = states(ClaudeCode, "out 2.1.100 (Claude Code)", "");
    assert!(matches!(old, ProgramState::TooOld { found } if found == "2.1.100"));
    let broken = states(ClaudeCode, "err cannot start sk-ant-secret\nexit 3", "");
    let ProgramState::Failed(e) = broken else {
        panic!("{broken:?}");
    };
    assert!(e.details().contains("cannot start"), "{e}");
    assert!(!e.details().contains("sk-ant"), "{e}");

    let new = "out codex-cli 0.180.0";
    let ready = states(Codex, new, "err Logged in using ChatGPT");
    assert!(matches!(ready, ProgramState::Ready { plan: Some(_) }));
    let key = states(Codex, new, "err API key configured - sk-abc***123");
    assert!(matches!(key, ProgramState::Ready { plan: None }));
    let out = states(Codex, new, "err Not logged in\nexit 1");
    assert!(matches!(out, ProgramState::SignedOut));
    let old = states(Codex, "out codex-cli 0.178.0", "");
    assert!(matches!(old, ProgramState::TooOld { .. }));
}

#[test]
fn signing_in_is_the_programs_own_work_and_can_be_cancelled() {
    let fake = FakeProgram::new("sign-in")
        .script("version", "out 2.1.354 (Claude Code)")
        .script(
            "login",
            "out opening https://example.com/?code=secret\nsleep 50",
        )
        .script("status", r#"out {"loggedIn":true}"#);
    let state = sign_in_at(Program::ClaudeCode, &fake.exe(), &AtomicBool::new(false));
    assert!(matches!(state, ProgramState::Ready { .. }), "{state:?}");

    let fake = FakeProgram::new("sign-in-cancel")
        .script("version", "out 2.1.354")
        .script("login", "linger\nsleep 60000")
        .script("status", "out {\"loggedIn\":false}\nexit 1");
    let cancel = AtomicBool::new(false);
    let started = Instant::now();
    let state = std::thread::scope(|s| {
        s.spawn(|| {
            fake.wait_until_started();
            cancel.store(true, Ordering::SeqCst);
        });
        sign_in_at(Program::ClaudeCode, &fake.exe(), &cancel)
    });
    assert!(matches!(state, ProgramState::SignedOut), "{state:?}");
    assert!(started.elapsed() < Duration::from_secs(40));
    // What a sign-in opened may be the person's browser: it is not ours to close.
    assert!(fake.left_something_running());

    // Nor does a finished sign-in wait for it.
    let fake = FakeProgram::new("sign-in-browser")
        .script("version", "out 2.1.354")
        .script("login", "linger")
        .script(
            "status",
            r#"out {"loggedIn":true,"subscriptionType":"pro"}"#,
        );
    let started = Instant::now();
    let state = sign_in_at(Program::ClaudeCode, &fake.exe(), &AtomicBool::new(false));
    assert!(matches!(state, ProgramState::Ready { .. }), "{state:?}");
    assert!(started.elapsed() < Duration::from_secs(40));
}

// --- Claude Code -----------------------------------------------------------------------------

#[test]
fn claude_streams_uses_the_open_game_and_remembers_the_session() {
    let call = r#"rpc ok {"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"get_dsl_slice","arguments":{"filter":"hero"}}}"#;
    let list = r#"rpc ok {"jsonrpc":"2.0","id":8,"method":"tools/list"}"#;
    let script = [
        "out a notice before the first message",
        "stdin",
        INIT,
        list,
        &claude_text("Miro la escena."),
        call,
        &claude_text("Listo."),
        &claude_done(),
    ]
    .join("\n");
    let fake = FakeProgram::new("claude-ok").script("turn", &script);
    let ran = turn(&fake, Program::ClaudeCode, None, &hello());

    assert!(matches!(ran.end, TurnEnd::Done), "{:?}", ran.end);
    assert_eq!(ran.text(), "Miro la escena.Listo.");
    assert_eq!(ran.session(), Some("s1"));
    assert_eq!(
        ran.calls,
        [("get_dsl_slice".to_string(), json!({"filter": "hero"}))]
    );
    assert_eq!(
        ran.committed(),
        [json!({"role": "assistant", "content": "Miro la escena.\n\nListo."})]
    );
    let log = fake.log();
    assert!(log.contains("stdin: Hola\n"), "{log}");
    assert!(
        log.contains("system: Eres \"Orbit\".\nSegunda línea."),
        "{log}"
    );
    assert!(
        log.contains("scene t mode=2d") && log.contains("AQID"),
        "{log}"
    );
    assert!(
        log.contains("make_model") && !log.contains("save_scene"),
        "{log}"
    );
    // Only the game's tools, and no trace of the token outside its environment.
    for part in [
        "--restricted",
        "--strict-mcp-config",
        "--tools||",
        "--permission-mode|dontAsk",
        "Bearer ${ORBIT_ENGINE_BRIDGE_TOKEN}",
        "env: CLAUDE_CODE_DISABLE_ADVISOR_TOOL=1\n",
        "env: ENABLE_TOOL_SEARCH=false\n",
    ] {
        assert!(log.contains(part), "missing {part}: {log}");
    }
    assert!(!log.contains("--resume"), "{log}");
    let left: Vec<_> = std::fs::read_dir(fake.work_dir()).unwrap().collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn claude_goes_on_with_the_session_and_retells_it_when_it_is_lost() {
    let ok = [INIT, &claude_text("Sí."), &claude_done()].join("\n");
    let fake = FakeProgram::new("claude-resume").script("turn", &format!("stdin\n{ok}"));
    let ran = turn(&fake, Program::ClaudeCode, Some("s1"), &talk());
    assert!(matches!(ran.end, TurnEnd::Done));
    let log = fake.log();
    assert!(log.contains("--resume|s1"), "{log}");
    assert!(log.contains("stdin: Otra más\n"), "{log}");

    let lost = r#"out {"type":"result","is_error":true,"errors":["No conversation found with session ID: s1"]}"#;
    let fake = FakeProgram::new("claude-lost")
        .script("turn", &format!("stdin\n{lost}\nexit 1"))
        .script("turn2", &format!("stdin\n{ok}"));
    let ran = turn(&fake, Program::ClaudeCode, Some("s1"), &talk());
    assert!(matches!(ran.end, TurnEnd::Done), "{:?}", ran.end);
    let log = fake.log();
    let second = log.split("args: ").nth(2).unwrap();
    assert!(!second.contains("--resume"), "{second}");
    assert!(second.contains("Agrega una moneda"), "{second}");
    assert!(
        second.contains("[The person's new message]\nOtra más"),
        "{second}"
    );
}

#[test]
fn a_message_is_never_taken_for_a_command() {
    let ok = [INIT, &claude_text("Hola."), &claude_done()].join("\n");
    let fake = FakeProgram::new("claude-slash").script("turn", &format!("stdin\n{ok}"));
    turn(
        &fake,
        Program::ClaudeCode,
        None,
        &[json!({"role": "user", "content": "/logout"})],
    );
    assert!(fake.log().contains("stdin: Message: /logout"));
}

#[test]
fn claude_is_stopped_if_it_offers_anything_else() {
    let init = |tools: &str, servers: &str| {
        format!(
            r#"stdin
out {{"type":"system","subtype":"init","session_id":"s1","tools":{tools},"mcp_servers":{servers}}}
{}
{}"#,
            claude_text("hola"),
            claude_done()
        )
    };
    let ours = r#"[{"name":"orbit"}]"#;
    let cases = [
        (
            r#"["mcp__orbit__get_entity","Bash"]"#,
            ours,
            ErrorKind::ProgramUnsafe,
        ),
        (r#"["mcp__other__read"]"#, ours, ErrorKind::ProgramUnsafe),
        (
            r#"["mcp__orbit__get_entity"]"#,
            r#"[{"name":"orbit"},{"name":"mail"}]"#,
            ErrorKind::ProgramUnsafe,
        ),
        ("[]", ours, ErrorKind::ProgramStopped),
    ];
    for (i, (tools, servers, kind)) in cases.into_iter().enumerate() {
        let fake =
            FakeProgram::new(&format!("claude-unsafe-{i}")).script("turn", &init(tools, servers));
        let ran = turn(&fake, Program::ClaudeCode, None, &hello());
        assert_eq!(ran.error().kind, kind, "{tools} {servers}");
        assert_eq!(ran.text(), "");
    }
    // Without a list there is no proof: nothing is shown and no tool runs.
    let call = r#"rpc ok {"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"apply_patch","arguments":{}}}"#;
    let said = r#"out {"type":"assistant","session_id":"s1","message":{"content":[]}}"#;
    let no_servers = r#"out {"type":"system","subtype":"init","tools":["mcp__orbit__get_entity"]}"#;
    let cases = [
        format!("stdin\n{}\n{}", claude_text("hola"), claude_done()),
        format!("stdin\n{said}\n{call}"),
        format!("stdin\n{no_servers}\n{}", claude_done()),
    ];
    for (i, script) in cases.into_iter().enumerate() {
        let fake = FakeProgram::new(&format!("claude-unlisted-{i}")).script("turn", &script);
        let ran = turn(&fake, Program::ClaudeCode, None, &hello());
        assert_eq!(ran.error().kind, ErrorKind::ProgramUnsafe, "{script}");
        assert_eq!((ran.text().as_str(), ran.calls.len()), ("", 0));
    }
    // Used without having been announced.
    let sneaky =
        r#"out {"type":"assistant","message":{"content":[{"type":"tool_use","name":"Read"}]}}"#;
    let fake =
        FakeProgram::new("claude-sneaky").script("turn", &format!("stdin\n{INIT}\n{sneaky}"));
    let ran = turn(&fake, Program::ClaudeCode, None, &hello());
    assert_eq!(ran.error().kind, ErrorKind::ProgramUnsafe);
}

#[test]
fn claude_errors_are_told_apart() {
    let cases = [
        (
            "authentication_failed",
            "Not logged in · Please run /login",
            ErrorKind::SignedOut,
        ),
        (
            "rate_limit",
            "You've hit your session limit · resets 3:45pm",
            ErrorKind::PlanLimit,
        ),
        (
            "rate_limit",
            "API Error: Request rejected (429)",
            ErrorKind::RateLimited,
        ),
        (
            "billing_error",
            "Credit balance is too low",
            ErrorKind::NoCredit,
        ),
        ("overloaded", "529", ErrorKind::Overloaded),
        (
            "invalid_request",
            "Prompt is too long",
            ErrorKind::ContextTooLong,
        ),
        ("unknown", "who knows", ErrorKind::Other),
    ];
    for (i, (category, words, kind)) in cases.into_iter().enumerate() {
        let fake = FakeProgram::new(&format!("claude-error-{i}"))
            .script("turn", &claude_error(category, words));
        let ran = turn(&fake, Program::ClaudeCode, None, &hello());
        assert_eq!(ran.error().kind, kind, "{category}: {words}");
        assert_eq!(ran.text(), "", "an error is not an answer");
    }
}

#[test]
fn a_plan_limit_says_when_it_ends() {
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 2 * 3600
        + 9 * 60
        + 30;
    let event = json!({"type": "rate_limit_event",
        "rate_limit_info": {"status": "rejected", "resetsAt": at}});
    let script = claude_error("rate_limit", "You've hit your weekly limit")
        .replace("stdin\n", &format!("stdin\nout {event}\n"));
    let fake = FakeProgram::new("claude-limit").script("turn", &script);
    let ran = turn(&fake, Program::ClaudeCode, None, &hello());
    assert_eq!(
        ran.error().user_message(Lang::Es),
        "Llegaste al límite de tu plan de Claude Code. Podrás usarlo otra vez en 2 h 10 min."
    );
    assert_eq!(
        ran.error().user_message(Lang::En),
        "You reached the limit of your Claude Code plan. You can use it again in 2 h 10 min."
    );
}

#[test]
fn a_program_that_dies_or_refuses_its_arguments_is_reported() {
    let fake = FakeProgram::new("claude-dies").script(
        "turn",
        &format!("stdin\n{INIT}\n{}\nerr crash\nexit 9", claude_text("Voy a")),
    );
    let ran = turn(&fake, Program::ClaudeCode, None, &hello());
    assert_eq!(ran.error().kind, ErrorKind::ProgramStopped);
    assert!(ran.error().details().contains("Some(9)"), "{}", ran.error());
    assert!(ran.error().details().contains("crash"), "{}", ran.error());

    let fake = FakeProgram::new("claude-old")
        .script("turn", "err error: unknown option '--restricted'\nexit 1");
    let ran = turn(&fake, Program::ClaudeCode, None, &hello());
    assert_eq!(ran.error().kind, ErrorKind::ProgramTooOld);

    let gone = FakeProgram::new("claude-gone");
    std::fs::remove_file(gone.exe()).unwrap();
    let ran = turn(&gone, Program::ClaudeCode, None, &hello());
    assert_eq!(ran.error().kind, ErrorKind::ProgramMissing);
}

#[test]
fn a_retry_forgets_what_the_failed_attempt_said() {
    let half = claude_text("A medias").lines().next().unwrap().to_string();
    let retry =
        r#"out {"type":"system","subtype":"api_retry","retry_delay_ms":1200,"error":"overloaded"}"#;
    let script = [
        "stdin",
        INIT,
        &half,
        retry,
        &claude_text("Entero."),
        &claude_done(),
    ]
    .join("\n");
    let fake = FakeProgram::new("claude-retry").script("turn", &script);
    let ran = turn(&fake, Program::ClaudeCode, None, &hello());
    assert!(ran.events.iter().any(|e| matches!(e,
        AgentEvent::Retrying { wait, error }
            if *wait == Duration::from_millis(1200) && error.kind == ErrorKind::Overloaded)));
    assert_eq!(ran.committed()[0]["content"], "Entero.");
}

#[test]
fn only_the_program_itself_reaches_the_game() {
    let patch = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"apply_patch","arguments":{}}}"#;
    let script = [
        "stdin",
        INIT,
        &format!("rpc wrong {patch}"),
        r#"rpc ok {"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"rpc ok {"jsonrpc":"2.0","id":2,"method":"server/discover"}"#,
        "rpc ok not-json",
        &claude_text("Fin."),
        &claude_done(),
    ]
    .join("\n");
    let fake = FakeProgram::new("bridge").script("turn", &script);
    let ran = turn(&fake, Program::ClaudeCode, None, &hello());
    assert!(matches!(ran.end, TurnEnd::Done));
    assert_eq!(ran.calls, []);
    let log = fake.log();
    let answers: Vec<&str> = log.lines().filter(|l| l.starts_with("rpc: ")).collect();
    assert!(answers[0].contains("401"), "{answers:?}");
    assert!(answers[1].contains("202"), "{answers:?}");
    assert!(answers[2].contains("-32601"), "{answers:?}");
    assert!(answers[3].contains("400"), "{answers:?}");
}

#[test]
fn too_many_steps_stop_the_reply() {
    let call = r#"rpc ok {"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_entity","arguments":{}}}"#;
    let mut script = vec!["stdin", INIT];
    script.extend(std::iter::repeat_n(call, MAX_TOOL_CALLS + 5));
    let fake = FakeProgram::new("claude-steps").script("turn", &script.join("\n"));
    let ran = turn(&fake, Program::ClaudeCode, None, &hello());
    assert!(matches!(ran.end, TurnEnd::StepLimit), "{:?}", ran.end);
    assert_eq!(ran.calls.len(), MAX_TOOL_CALLS);
}

// --- Codex -----------------------------------------------------------------------------------

fn codex_script(isolated: bool, rest: &[&str]) -> String {
    let start = format!(
        r#"wait "initialize"
out {{"id":1,"result":{{"userAgent":"x"}}}}
wait "initialized"
wait "thread/start"
out {{"id":2,"result":{{"isolatedDynamicTools":{isolated},"thread":{{"id":"thr"}}}}}}"#
    );
    let mut script = vec![start];
    script.extend(rest.iter().map(|s| s.to_string()));
    script.join("\n")
}

const TURN_STARTED: &str =
    "wait \"turn/start\"\nout {\"id\":3,\"result\":{\"turn\":{\"id\":\"turn\"}}}";

#[test]
fn codex_talks_uses_the_open_game_and_never_gets_an_approval() {
    let script = codex_script(
        true,
        &[
            TURN_STARTED,
            r#"out {"method":"item/started","params":{"item":{"type":"dynamicToolCall","id":"c"}}}"#,
            r#"out {"id":60,"method":"item/tool/call","params":{"tool":"get_dsl_slice","arguments":{"filter":"hero"}}}"#,
            "wait contentItems",
            r#"out {"id":61,"method":"item/commandExecution/requestApproval","params":{"command":"ls"}}"#,
            "wait -32601",
            r#"out {"method":"item/agentMessage/delta","params":{"delta":"Listo."}}"#,
            r#"out {"method":"item/completed","params":{"item":{"type":"agentMessage","text":"Listo."}}}"#,
            r#"out {"method":"turn/completed","params":{"turn":{"status":"completed"}}}"#,
            "wait never",
        ],
    );
    let fake = FakeProgram::new("codex-ok").script("turn", &script);
    let ran = turn(&fake, Program::Codex, None, &talk());
    assert!(matches!(ran.end, TurnEnd::Done), "{:?}", ran.end);
    assert_eq!(ran.text(), "Listo.");
    assert_eq!(ran.calls[0].0, "get_dsl_slice");
    assert_eq!(
        ran.committed(),
        [json!({"role": "assistant", "content": "Listo."})]
    );
    let log = fake.log();
    let sent: Vec<Value> = log
        .lines()
        .filter_map(|l| l.strip_prefix("got: "))
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let thread = &sent[2]["params"];
    assert_eq!(thread["isolatedDynamicTools"], true);
    assert_eq!(thread["environments"], json!([]));
    assert_eq!(thread["ephemeral"], true);
    assert_eq!(thread["approvalPolicy"], "never");
    assert_eq!(thread["sandbox"], "read-only");
    assert_eq!(thread["dynamicTools"].as_array().unwrap().len(), 9);
    let asked = sent[3]["params"]["input"][0]["text"].as_str().unwrap();
    assert!(asked.contains("Agrega una moneda") && asked.ends_with("Otra más"));
    assert_eq!(sent[4]["result"]["success"], true);
    assert_eq!(
        sent[4]["result"]["contentItems"][0]["text"],
        "scene t mode=2d"
    );
}

#[test]
fn codex_without_isolation_never_gets_the_message() {
    let fake =
        FakeProgram::new("codex-open").script("turn", &codex_script(false, &["wait turn/start"]));
    let ran = turn(&fake, Program::Codex, None, &hello());
    assert_eq!(ran.error().kind, ErrorKind::ProgramTooOld);
    assert!(!fake.log().contains("Hola"), "{}", fake.log());
}

#[test]
fn codex_errors_are_told_apart() {
    let failed = |info: &str| {
        format!(
            r#"out {{"method":"turn/completed","params":{{"turn":{{"status":"failed","error":{{"message":"m","codexErrorInfo":{info}}}}}}}}}"#
        )
    };
    let shell = r#"out {"method":"item/started","params":{"item":{"type":"commandExecution"}}}"#;
    let cases = [
        (failed(r#""usageLimitExceeded""#), ErrorKind::PlanLimit),
        (failed(r#""unauthorized""#), ErrorKind::SignedOut),
        (
            failed(r#""contextWindowExceeded""#),
            ErrorKind::ContextTooLong,
        ),
        (
            failed(r#"{"httpConnectionFailed":{"httpStatusCode":503}}"#),
            ErrorKind::Network,
        ),
        (
            failed(r#"{"responseStreamConnectionFailed":{"httpStatusCode":401}}"#),
            ErrorKind::SignedOut,
        ),
        (failed("null"), ErrorKind::Other),
        (shell.to_string(), ErrorKind::ProgramUnsafe),
        ("exit 4".to_string(), ErrorKind::ProgramStopped),
    ];
    for (i, (line, kind)) in cases.into_iter().enumerate() {
        let fake = FakeProgram::new(&format!("codex-error-{i}")).script(
            "turn",
            &codex_script(true, &[TURN_STARTED, &line, "wait never"]),
        );
        let ran = turn(&fake, Program::Codex, None, &hello());
        assert_eq!(ran.error().kind, kind, "{line}");
    }
}

// --- Nothing is left behind ------------------------------------------------------------------

/// On Windows only what a program that is still there started can be found.
#[cfg(unix)]
#[test]
fn what_a_crashed_program_started_ends_too() {
    let script = format!("stdin\n{INIT}\nlinger\nsleep 300\nexit 9");
    let fake = FakeProgram::new("claude-crash").script("turn", &script);
    let ran = turn(&fake, Program::ClaudeCode, None, &hello());
    assert_eq!(ran.error().kind, ErrorKind::ProgramStopped);
    fake.wait_until_started();
    assert!(!fake.left_something_running());
}

#[test]
fn a_program_that_stops_reading_can_still_be_stopped() {
    let fake = FakeProgram::new("codex-deaf").script("turn", "linger\nsleep 60000");
    let long = "a".repeat(4 * 1024 * 1024);
    let tools = tool_defs(ToolSet::Assistant { images: false });
    let cancel = AtomicBool::new(false);
    let end = std::thread::scope(|s| {
        s.spawn(|| {
            fake.wait_until_started();
            cancel.store(true, Ordering::SeqCst);
        });
        run_program_turn(
            ProgramTurn {
                program: Program::Codex,
                exe: Some(fake.exe()),
                // More than fits in the pipe, in the first message.
                model: &long,
                system: "s",
                tools: &tools,
                history: &hello(),
                session: None,
                dir: &fake.work_dir(),
            },
            &mut Host { calls: vec![] },
            &mut |_| {},
            &cancel,
        )
    });
    assert!(matches!(end, TurnEnd::Cancelled), "{end:?}");
    assert!(!fake.left_something_running());
}

#[test]
fn stopping_ends_the_program_and_what_it_started_at_once() {
    let script = format!("stdin\nlinger\n{INIT}\n{}\nsleep 60000", claude_text("Voy"));
    let fake = FakeProgram::new("claude-stop").script("turn", &script);
    let tools = tool_defs(ToolSet::Assistant { images: false });
    let cancel = AtomicBool::new(false);
    let mut stopped = None;
    let end = run_program_turn(
        ProgramTurn {
            program: Program::ClaudeCode,
            exe: Some(fake.exe()),
            model: "haiku",
            system: "s",
            tools: &tools,
            history: &hello(),
            session: None,
            dir: &fake.work_dir(),
        },
        &mut Host { calls: vec![] },
        &mut |e| {
            if matches!(e, AgentEvent::Text(_)) {
                fake.wait_until_started();
                cancel.store(true, Ordering::SeqCst);
                stopped = Some(Instant::now());
            }
        },
        &cancel,
    );
    assert!(matches!(end, TurnEnd::Cancelled), "{end:?}");
    assert!(stopped.unwrap().elapsed() < Duration::from_secs(3));
    assert!(fake.log().contains("--model|haiku"));
    assert!(!fake.left_something_running());
}
