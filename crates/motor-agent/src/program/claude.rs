//! Claude Code, one `claude -p` per reply, with its streaming JSON output.
//!
//! Isolation is Claude Code's own: `--restricted` ignores the person's and the project's
//! settings (with their hooks and plugins), `--strict-mcp-config` their MCP servers, `--tools ""`
//! removes every built-in tool. The first message lists what is left, and anything besides the
//! game's tools ends the reply before the model answers.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use super::bridge::Bridge;
use super::process::{command, Finished, Proc};
use super::{
    start_proc, whole_conversation, Driver, Input, Program, ProgramState, ProgramTurn, Said, Step,
};
use crate::{AgentError, AgentEvent, ErrorKind, ToolOutcome, TurnEnd};

const PROGRAM: Program = Program::ClaudeCode;
const TOOL_PREFIX: &str = "mcp__orbit__";
const TOKEN_VAR: &str = "ORBIT_ENGINE_BRIDGE_TOKEN";

/// `claude auth status` answers in JSON.
pub fn state(done: &Finished) -> ProgramState {
    let status: Value = serde_json::from_str(&done.out).unwrap_or_default();
    match status["loggedIn"].as_bool() {
        Some(true) => ProgramState::Ready {
            plan: status["subscriptionType"].as_str().map(str::to_string),
        },
        Some(false) => ProgramState::SignedOut,
        None => ProgramState::Failed(PROGRAM.error(
            ErrorKind::ProgramStopped,
            format!("`auth status` ended with {:?}: {}", done.code, done.err),
        )),
    }
}

/// This reply's instructions and server address, removed when it ends.
struct Files(PathBuf);

impl Files {
    fn write(dir: &Path, system: &str, bridge: &Bridge) -> std::io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let name = format!(
            "reply-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let files = Self(dir.join(name));
        std::fs::create_dir_all(&files.0)?;
        std::fs::write(files.system(), system)?;
        let servers = json!({"mcpServers": {"orbit": {
            "type": "http",
            "url": bridge.url(),
            // Claude Code fills this in from its environment; the token is never on disk.
            "headers": {"Authorization": format!("Bearer ${{{TOKEN_VAR}}}")},
            "alwaysLoad": true,
            "timeout": 600_000,
        }}});
        std::fs::write(files.servers(), servers.to_string())?;
        Ok(files)
    }

    fn system(&self) -> PathBuf {
        self.0.join("system.md")
    }

    fn servers(&self) -> PathBuf {
        self.0.join("mcp.json")
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Claude {
    // Dropped in this order: the program first, then what it uses.
    proc: Proc,
    _bridge: Bridge,
    _files: Files,
    said: Said,
    ready: bool,
    announced: bool,
    /// Category and words of the last error it reported.
    error: Option<(String, String)>,
    /// When the plan's limit ends, in Unix seconds.
    resets_at: Option<u64>,
}

pub fn start(
    turn: &ProgramTurn,
    exe: &Path,
    session: Option<String>,
    tx: Sender<Input>,
) -> Result<Box<dyn Driver>, AgentError> {
    let io = |e: std::io::Error| PROGRAM.error(ErrorKind::Other, e.to_string());
    let bridge = Bridge::start(turn.tools.to_vec(), tx.clone()).map_err(io)?;
    let files = Files::write(turn.dir, turn.system, &bridge).map_err(io)?;

    let mut cmd = command(exe);
    cmd.current_dir(turn.dir)
        .args(["-p", "--output-format", "stream-json", "--verbose"])
        .args(["--include-partial-messages", "--restricted"])
        .args(["--strict-mcp-config", "--mcp-config"])
        .arg(files.servers())
        .args(["--tools", "", "--allowedTools", "mcp__orbit__*"])
        .args(["--permission-mode", "dontAsk", "--disable-slash-commands"])
        .args(["--no-chrome", "--system-prompt-file"])
        .arg(files.system())
        .env(TOKEN_VAR, bridge.token())
        .env("CLAUDE_CODE_DISABLE_CLAUDE_MDS", "1")
        .env("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1")
        // These two reach the model without being in the list of the first message.
        .env("CLAUDE_CODE_DISABLE_ADVISOR_TOOL", "1")
        .env("ENABLE_TOOL_SEARCH", "false");
    // The bridge is on this computer: never through the person's proxy.
    let direct = ["NO_PROXY", "no_proxy"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|v| !v.is_empty()))
        .map_or("127.0.0.1".to_string(), |v| format!("{v},127.0.0.1"));
    cmd.env("NO_PROXY", &direct).env("no_proxy", &direct);
    if !turn.model.is_empty() {
        cmd.args(["--model", turn.model]);
    }
    let mut message = match &session {
        Some(id) => {
            cmd.args(["--resume", id]);
            let last = turn.history.last();
            last.and_then(|m| m["content"].as_str())
                .unwrap_or_default()
                .to_string()
        }
        None => whole_conversation(turn.history),
    };
    if message.starts_with('/') {
        // Claude Code would take it for one of its commands.
        message.insert_str(0, "Message: ");
    }
    let mut proc = start_proc(PROGRAM, &mut cmd, tx)?;
    // Taken, so its input closes after the message.
    if let Some(stdin) = proc.stdin.take() {
        let _ = stdin.send(message.into_bytes());
    }
    Ok(Box::new(Claude {
        proc,
        _bridge: bridge,
        _files: files,
        said: Said::default(),
        ready: false,
        announced: false,
        error: None,
        resets_at: None,
    }))
}

impl Driver for Claude {
    fn line(&mut self, line: &Value, on_event: &mut dyn FnMut(AgentEvent)) -> Step {
        match line["type"].as_str().unwrap_or_default() {
            "system" => match line["subtype"].as_str().unwrap_or_default() {
                "init" => {
                    if let Err(e) = only_our_tools(line) {
                        return Step::End(TurnEnd::Failed(e));
                    }
                    self.ready = true;
                }
                "api_retry" => {
                    let wait = line["retry_delay_ms"].as_f64().unwrap_or(0.0).max(0.0);
                    let kind = kind_of(line["error"].as_str().unwrap_or_default(), "");
                    let error = PROGRAM.error(kind, line["error"].to_string());
                    let wait = Duration::from_millis(wait as u64);
                    self.said.retry(wait, error, on_event);
                }
                _ => {}
            },
            "rate_limit_event" if line["rate_limit_info"]["status"] == "rejected" => {
                self.resets_at = line["rate_limit_info"]["resetsAt"].as_u64();
            }
            "stream_event" if line["parent_tool_use_id"].is_null() => {
                self.stream(line, on_event);
            }
            // It must list what the model can use before the model says anything.
            "assistant" if !self.ready && line["error"].is_null() => {
                return Step::End(TurnEnd::Failed(unsafe_tools("not listed")));
            }
            "assistant" => {
                self.announce(line, on_event);
                let blocks = line["message"]["content"].as_array();
                for block in blocks.into_iter().flatten() {
                    let name = block["name"].as_str().unwrap_or_default();
                    if block["type"] == "tool_use" && !name.starts_with(TOOL_PREFIX) {
                        return Step::End(TurnEnd::Failed(unsafe_tools(name)));
                    }
                    if let (Some(category), Some(text)) =
                        (line["error"].as_str(), block["text"].as_str())
                    {
                        self.error = Some((category.to_string(), text.to_string()));
                    }
                }
            }
            "result" => return Step::End(self.result(line, on_event)),
            _ => {}
        }
        Step::Go
    }

    fn ready(&self) -> bool {
        self.ready
    }

    fn proc(&self) -> &Proc {
        &self.proc
    }

    fn answer(&mut self, _id: Value, _outcome: &ToolOutcome) {
        // Tools arrive and are answered through the bridge.
    }

    fn closed(&mut self) -> AgentError {
        let code = self.proc.wait(Duration::from_secs(1)).flatten();
        let text = self.proc.error_text();
        let kind = if text.contains("unknown option") {
            ErrorKind::ProgramTooOld
        } else {
            ErrorKind::ProgramStopped
        };
        PROGRAM.error(
            kind,
            format!("ended with {code:?} before finishing: {text}"),
        )
    }
}

impl Claude {
    fn stream(&mut self, line: &Value, on_event: &mut dyn FnMut(AgentEvent)) {
        let event = &line["event"];
        if !self.ready {
            return;
        }
        match event["type"].as_str().unwrap_or_default() {
            "content_block_delta" => {
                let delta = &event["delta"];
                let text = |name: &str| delta[name].as_str().filter(|t| !t.is_empty());
                if let Some(words) = text("text") {
                    self.announce(line, on_event);
                    self.said.push(words, on_event);
                } else if let Some(note) = text("thinking") {
                    on_event(AgentEvent::Progress(note.to_string()));
                }
            }
            "message_stop" => self.said.keep(on_event),
            _ => {}
        }
    }

    /// Once the model answers, Claude Code has saved the conversation and can go on with it.
    fn announce(&mut self, line: &Value, on_event: &mut dyn FnMut(AgentEvent)) {
        if let (false, Some(id)) = (self.announced, line["session_id"].as_str()) {
            self.announced = true;
            on_event(AgentEvent::Session(id.to_string()));
        }
    }

    fn result(&mut self, line: &Value, on_event: &mut dyn FnMut(AgentEvent)) -> TurnEnd {
        let text = line["result"].as_str().unwrap_or_default();
        if line["is_error"].as_bool() == Some(true) {
            let errors = line["errors"].to_string();
            if errors.contains("No conversation found") {
                return TurnEnd::Failed(PROGRAM.error(ErrorKind::SessionLost, errors));
            }
            let (category, said) = self.error.take().unwrap_or_default();
            let words = if said.is_empty() { text } else { &said };
            let details = format!("{category}: {words} {errors}");
            let wait = self.resets_at.and_then(|at| {
                let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
                Duration::from_secs(at).checked_sub(now)
            });
            let error = PROGRAM
                .error(kind_of(&category, words), details)
                .with_retry_after(wait);
            return TurnEnd::Failed(error);
        }
        if !self.ready {
            return TurnEnd::Failed(unsafe_tools("not listed"));
        }
        self.announce(line, on_event);
        if line["stop_reason"] == "refusal" {
            return TurnEnd::Refused;
        }
        if self.said.text.is_empty() && !text.is_empty() {
            self.said.push(text, on_event);
        }
        self.said.finish(on_event);
        // It is saving the conversation; ending it now could lose this reply.
        self.proc.wait(Duration::from_secs(3));
        TurnEnd::Done
    }
}

/// Checks Claude Code's own list of what the model can use.
fn only_our_tools(init: &Value) -> Result<(), AgentError> {
    let names = |list: &Value, key: Option<&str>| -> Vec<String> {
        list.as_array()
            .into_iter()
            .flatten()
            .map(|v| key.map_or(v, |k| &v[k]))
            .map(|v| v.as_str().unwrap_or("?").to_string())
            .collect()
    };
    let tools = names(&init["tools"], None);
    let servers = names(&init["mcp_servers"], Some("name"));
    if let Some(other) = tools.iter().find(|name| !name.starts_with(TOOL_PREFIX)) {
        return Err(unsafe_tools(other));
    }
    if let Some(other) = servers.iter().find(|name| *name != "orbit") {
        return Err(unsafe_tools(other));
    }
    if !init["mcp_servers"].is_array() {
        return Err(unsafe_tools("servers not listed"));
    }
    if tools.is_empty() {
        return Err(PROGRAM.error(
            ErrorKind::ProgramStopped,
            format!(
                "it could not reach the game's tools: {}",
                init["mcp_servers"]
            ),
        ));
    }
    Ok(())
}

fn unsafe_tools(name: &str) -> AgentError {
    PROGRAM.error(ErrorKind::ProgramUnsafe, format!("unexpected tool: {name}"))
}

/// Claude Code's error categories, and its words where a category means two things.
fn kind_of(category: &str, words: &str) -> ErrorKind {
    let has = |text: &str| words.to_lowercase().contains(text);
    match category {
        "authentication_failed" => ErrorKind::SignedOut,
        "billing_error" => ErrorKind::NoCredit,
        "rate_limit" if has("hit your") || has("usage limit") || has("spend limit") => {
            ErrorKind::PlanLimit
        }
        "rate_limit" => ErrorKind::RateLimited,
        "overloaded" | "server_error" => ErrorKind::Overloaded,
        "model_not_found" => ErrorKind::ModelNotFound,
        _ if has("prompt is too long") => ErrorKind::ContextTooLong,
        _ if has("please run /login") => ErrorKind::SignedOut,
        _ if has("unable to connect") || has("connection error") => ErrorKind::Network,
        _ => ErrorKind::Other,
    }
}
