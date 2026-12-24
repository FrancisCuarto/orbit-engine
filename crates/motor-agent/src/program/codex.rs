//! Codex, one `codex app-server` per reply, over JSON-RPC on its standard input and output.
//!
//! Isolation is Codex's own: a thread with `isolatedDynamicTools` has only the tools given here,
//! "without inherited instructions, MCP or built-in tools". Codex confirms it in its answer;
//! without that confirmation nothing is sent to the model. Such threads cannot be resumed, so
//! each reply starts with the conversation so far.

use std::path::Path;
use std::sync::mpsc::Sender;
use std::time::Duration;

use serde_json::{json, Value};

use super::process::{command, Finished, Proc};
use super::{
    start_proc, whole_conversation, Driver, Input, Program, ProgramState, ProgramTurn, Said, Step,
};
use crate::{AgentError, AgentEvent, ErrorKind, ToolOutcome, TurnEnd};
use motor_tools::base64_encode;

const PROGRAM: Program = Program::Codex;
const INITIALIZE: u64 = 1;
const THREAD: u64 = 2;
const TURN: u64 = 3;

/// `codex login status` answers in words, on its error output.
pub fn state(done: &Finished) -> ProgramState {
    let said = format!("{}{}", done.out, done.err);
    if done.code == Some(0) {
        let plan = said
            .contains("using ChatGPT")
            .then(|| "ChatGPT".to_string());
        ProgramState::Ready { plan }
    } else if said.contains("Not logged in") {
        ProgramState::SignedOut
    } else {
        ProgramState::Failed(PROGRAM.error(
            ErrorKind::ProgramStopped,
            format!("`login status` ended with {:?}: {said}", done.code),
        ))
    }
}

struct Codex {
    proc: Proc,
    thread: Value,
    message: String,
    said: Said,
}

pub fn start(
    turn: &ProgramTurn,
    exe: &Path,
    tx: Sender<Input>,
) -> Result<Box<dyn Driver>, AgentError> {
    let mut cmd = command(exe);
    cmd.current_dir(turn.dir).arg("app-server");
    let proc = start_proc(PROGRAM, &mut cmd, tx)?;
    let tools: Vec<Value> = turn
        .tools
        .iter()
        .map(|tool| {
            json!({
                "type": "function",
                "name": tool.name,
                "description": tool.description,
                "inputSchema": tool.input_schema,
            })
        })
        .collect();
    let mut thread = json!({
        "cwd": turn.dir,
        "ephemeral": true,
        "isolatedDynamicTools": true,
        "environments": [],
        "dynamicTools": tools,
        "baseInstructions": turn.system,
        "developerInstructions": "Use only the tools of the open game.",
        // Second line of defence; an isolated thread has nothing to approve or to write with.
        "approvalPolicy": "never",
        "sandbox": "read-only",
        "config": {"web_search": "disabled"},
    });
    if !turn.model.is_empty() {
        thread["model"] = json!(turn.model);
    }
    let codex = Codex {
        proc,
        thread,
        message: whole_conversation(turn.history),
        said: Said::default(),
    };
    codex.send(
        &json!({"id": INITIALIZE, "method": "initialize", "params": {
            "clientInfo": {
                "name": "orbit_engine",
                "title": "Orbit Engine Studio",
                "version": env!("CARGO_PKG_VERSION"),
            },
            "capabilities": {"experimentalApi": true},
        }}),
    );
    Ok(Box::new(codex))
}

impl Codex {
    fn send(&self, message: &Value) {
        if let Some(stdin) = &self.proc.stdin {
            let _ = stdin.send(format!("{message}\n").into_bytes());
        }
    }

    fn response(&mut self, id: u64, line: &Value) -> Step {
        if !line["error"].is_null() {
            let words = line["error"]["message"].as_str().unwrap_or_default();
            let kind = kind_of(&Value::Null, words);
            return Step::End(TurnEnd::Failed(PROGRAM.error(kind, words)));
        }
        let result = &line["result"];
        match id {
            INITIALIZE => {
                self.send(&json!({"method": "initialized"}));
                let params = std::mem::take(&mut self.thread);
                self.send(&json!({"id": THREAD, "method": "thread/start", "params": params}));
            }
            THREAD => {
                if result["isolatedDynamicTools"] != true {
                    let error = PROGRAM.error(
                        ErrorKind::ProgramTooOld,
                        "it did not confirm a thread with only the game's tools",
                    );
                    return Step::End(TurnEnd::Failed(error));
                }
                let input = json!([{"type": "text", "text": std::mem::take(&mut self.message)}]);
                self.send(&json!({"id": TURN, "method": "turn/start", "params": {
                    "threadId": result["thread"]["id"],
                    "input": input,
                }}));
            }
            _ => {}
        }
        Step::Go
    }
}

impl Driver for Codex {
    fn line(&mut self, line: &Value, on_event: &mut dyn FnMut(AgentEvent)) -> Step {
        let params = &line["params"];
        let Some(method) = line["method"].as_str() else {
            return self.response(line["id"].as_u64().unwrap_or(0), line);
        };
        match method {
            "item/tool/call" => {
                return Step::Call {
                    name: params["tool"].as_str().unwrap_or_default().to_string(),
                    input: params["arguments"].clone(),
                    id: line["id"].clone(),
                }
            }
            // Any other request (an approval, a question): never granted.
            _ if !line["id"].is_null() => {
                let error = json!({"code": -32601, "message": "not available in Orbit Engine"});
                self.send(&json!({"id": line["id"], "error": error}));
            }
            "item/agentMessage/delta" => {
                let words = params["delta"].as_str().unwrap_or_default();
                self.said.push(words, on_event);
            }
            "item/reasoning/summaryTextDelta" => {
                let note = params["delta"].as_str().unwrap_or_default();
                on_event(AgentEvent::Progress(note.to_string()));
            }
            "item/started" => {
                let kind = params["item"]["type"].as_str().unwrap_or_default();
                if !matches!(
                    kind,
                    "userMessage"
                        | "agentMessage"
                        | "reasoning"
                        | "plan"
                        | "contextCompaction"
                        | "dynamicToolCall"
                ) {
                    let what = format!("unexpected action: {kind}");
                    let error = PROGRAM.error(ErrorKind::ProgramUnsafe, what);
                    return Step::End(TurnEnd::Failed(error));
                }
            }
            "item/completed" if params["item"]["type"] == "agentMessage" => {
                self.said.keep(on_event);
            }
            "error" if params["willRetry"] == true => {
                let error = turn_error(&params["error"]);
                self.said.retry(Duration::from_secs(1), error, on_event);
            }
            "turn/completed" => {
                let turn = &params["turn"];
                if turn["status"] != "completed" {
                    return Step::End(TurnEnd::Failed(turn_error(&turn["error"])));
                }
                self.said.finish(on_event);
                return Step::End(TurnEnd::Done);
            }
            _ => {}
        }
        Step::Go
    }

    fn ready(&self) -> bool {
        // Without a confirmed thread the model never got the message, so it calls nothing.
        true
    }

    fn proc(&self) -> &Proc {
        &self.proc
    }

    fn answer(&mut self, id: Value, outcome: &ToolOutcome) {
        let mut items = vec![json!({"type": "inputText", "text": outcome.text})];
        if let Some(png) = &outcome.image_png {
            let url = format!("data:image/png;base64,{}", base64_encode(png));
            items.push(json!({"type": "inputImage", "imageUrl": url}));
        }
        self.send(&json!({"id": id, "result": {
            "contentItems": items,
            "success": !outcome.is_error,
        }}));
    }

    fn closed(&mut self) -> AgentError {
        let code = self.proc.wait(Duration::from_secs(1)).flatten();
        let text = self.proc.error_text();
        PROGRAM.error(
            ErrorKind::ProgramStopped,
            format!("ended with {code:?} before finishing: {text}"),
        )
    }
}

fn turn_error(error: &Value) -> AgentError {
    let words = error["message"].as_str().unwrap_or_default();
    let info = &error["codexErrorInfo"];
    PROGRAM.error(kind_of(info, words), format!("{info}: {words}"))
}

fn kind_of(info: &Value, words: &str) -> ErrorKind {
    let http = info
        .as_object()
        .and_then(|o| o.values().next())
        .and_then(|v| v["httpStatusCode"].as_u64());
    match info.as_str().unwrap_or_default() {
        "usageLimitExceeded"
        | "apiKeySpendLimitExceeded"
        | "projectSpendLimitExceeded"
        | "organizationSpendLimitExceeded"
        | "gatewaySpendLimitExceeded" => ErrorKind::PlanLimit,
        "unauthorized" => ErrorKind::SignedOut,
        "contextWindowExceeded" | "sessionBudgetExceeded" => ErrorKind::ContextTooLong,
        "rateLimitExceeded" => ErrorKind::RateLimited,
        "serverOverloaded" | "internalServerError" => ErrorKind::Overloaded,
        "modelNotFound" => ErrorKind::ModelNotFound,
        "cyberPolicy" | "bioPolicy" | "misalignmentPolicyViolation" => ErrorKind::Refused,
        _ if http == Some(401) || words.contains("401 Unauthorized") => ErrorKind::SignedOut,
        _ if http == Some(429) => ErrorKind::RateLimited,
        _ if info.is_object() => ErrorKind::Network,
        _ => ErrorKind::Other,
    }
}
