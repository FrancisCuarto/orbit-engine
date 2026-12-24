//! The assistant through a program the person already has, signed in with their own account:
//! Claude Code or Codex.
//!
//! The program is the person's own, unmodified. It signs in by itself, in its maker's page;
//! nothing here reads, copies or passes on its credentials. Each reply is one run of the
//! program, limited to the tools of the open game, and ends with it.

mod bridge;
mod claude;
mod codex;
mod process;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use motor_tools::ToolDef;
use serde_json::{json, Value};

use crate::agent::{error_outcome, STEP_LIMIT_TEXT};
use crate::{AgentError, AgentEvent, ErrorKind, ToolHost, ToolOutcome, TurnEnd, MAX_TOOL_CALLS};
use process::{command, run, Finished, Proc, Reach, OUTPUT_PATIENCE};

pub use process::stop_all_programs;

const VERSION_LIMIT: Duration = Duration::from_secs(20);
const STATUS_LIMIT: Duration = Duration::from_secs(30);
const SIGN_IN_LIMIT: Duration = Duration::from_secs(15 * 60);
/// How long a program may say nothing: before its first message, and after.
const SILENCE_LIMITS: [Duration; 2] = [Duration::from_secs(2 * 60), Duration::from_secs(10 * 60)];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Program {
    ClaudeCode,
    Codex,
}

/// What the person has to do next to use a program.
#[derive(Debug, Clone)]
pub enum ProgramState {
    NotInstalled,
    TooOld {
        found: String,
    },
    SignedOut,
    /// Signed in only through its own settings file (a key, a helper), which replies do not load
    /// because it can also hold hooks and permissions.
    OnlyInItsSettings,
    /// `plan` is the subscription, when the program says it uses one.
    Ready {
        plan: Option<String>,
    },
    Failed(AgentError),
}

impl Program {
    pub const ALL: [Program; 2] = [Program::ClaudeCode, Program::Codex];

    /// The program's own name, for messages.
    pub fn name(self) -> &'static str {
        match self {
            Program::ClaudeCode => "Claude Code",
            Program::Codex => "Codex",
        }
    }

    fn file_stem(self) -> &'static str {
        match self {
            Program::ClaudeCode => "claude",
            Program::Codex => "codex",
        }
    }

    /// The oldest version with everything a reply needs, above all the switches that take away
    /// every tool that is not the game's.
    fn oldest(self) -> [u32; 3] {
        match self {
            Program::ClaudeCode => [2, 1, 248],
            Program::Codex => [0, 179, 0],
        }
    }

    /// The maker's page on how to install it.
    pub fn install_url(self) -> &'static str {
        match self {
            Program::ClaudeCode => "https://code.claude.com/docs/en/setup",
            Program::Codex => "https://learn.chatgpt.com/docs/codex/cli",
        }
    }

    /// The maker's own command to install it on this system.
    pub fn install_command(self) -> &'static str {
        match (self, cfg!(windows)) {
            (Program::ClaudeCode, false) => "curl -fsSL https://claude.ai/install.sh | bash",
            (Program::ClaudeCode, true) => "irm https://claude.ai/install.ps1 | iex",
            (Program::Codex, false) => "curl -fsSL https://chatgpt.com/codex/install.sh | sh",
            (Program::Codex, true) => {
                "powershell -ExecutionPolicy ByPass -c \"irm https://chatgpt.com/codex/install.ps1 | iex\""
            }
        }
    }

    pub fn update_command(self) -> &'static str {
        match self {
            Program::ClaudeCode => "claude update",
            // Its maker's update is the same installer again.
            Program::Codex => self.install_command(),
        }
    }

    pub fn sign_in_command(self) -> &'static str {
        match self {
            Program::ClaudeCode => "claude auth login",
            Program::Codex => "codex login",
        }
    }

    fn error(self, kind: ErrorKind, details: impl AsRef<str>) -> AgentError {
        AgentError::new(kind, self.name(), process::scrub(details.as_ref()))
    }
}

/// Where the program is installed. Looks beyond this process's `PATH`: an app opened from an
/// icon does not get the one the terminal has. May take a few seconds; not for the UI thread.
pub fn find_program(program: Program) -> Option<PathBuf> {
    find_in(program, &search_dirs()).or_else(|| ask_shell(program))
}

fn find_in(program: Program, dirs: &[PathBuf]) -> Option<PathBuf> {
    let endings: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd"]
    } else {
        &[""]
    };
    dirs.iter()
        // A relative entry would run whatever is in the folder Studio was started from.
        .filter(|dir| dir.is_absolute())
        .flat_map(|dir| {
            endings
                .iter()
                .map(move |end| dir.join(format!("{}{end}", program.file_stem())))
        })
        .find(|path| path.is_file())
}

/// `PATH`, then the folders the official installers and the usual package managers use.
fn search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    if let Some(home) = std::env::home_dir() {
        dirs.extend(
            [
                ".local/bin",
                ".claude/local",
                ".codex/bin",
                ".npm-global/bin",
                ".bun/bin",
                ".volta/bin",
                ".local/share/pnpm",
                "Library/pnpm",
            ]
            .map(|dir| home.join(dir)),
        );
        // Node version managers keep one folder per version; the newest goes first.
        let versions = home.join(".nvm/versions/node");
        let mut nodes: Vec<PathBuf> = std::fs::read_dir(versions)
            .map(|entries| entries.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        nodes.sort_by_key(|dir| {
            let name = dir.file_name().unwrap_or_default();
            parse_version(&name.to_string_lossy())
        });
        dirs.extend(nodes.into_iter().rev().map(|dir| dir.join("bin")));
    }
    dirs.extend(var("APPDATA").map(|dir| dir.join("npm")));
    dirs.extend(var("LOCALAPPDATA").into_iter().flat_map(|dir| {
        [
            dir.join("Microsoft/WinGet/Links"),
            dir.join("Programs/OpenAI/Codex/bin"),
        ]
    }));
    if cfg!(unix) {
        dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from));
    }
    dirs
}

/// Asks the person's login shell, for programs installed somewhere unusual.
fn ask_shell(program: Program) -> Option<PathBuf> {
    if cfg!(windows) {
        return None;
    }
    let shell = PathBuf::from(std::env::var_os("SHELL")?);
    let question = format!("command -v {}", program.file_stem());
    let mut cmd = command(&shell);
    cmd.args(["-l", "-c", &question]);
    // Its profile may start things the person wants to keep, such as a key agent.
    let limit = Duration::from_secs(5);
    let answer = run(&mut cmd, Reach::Itself, limit, &AtomicBool::new(false)).ok()??;
    answer
        .out
        .lines()
        .rev()
        .map(PathBuf::from)
        .find(|path| path.is_absolute() && path.is_file())
}

/// Finds out what the person has to do next to use `program`. Blocks; not for the UI thread.
pub fn check_program(program: Program) -> ProgramState {
    match find_program(program) {
        Some(exe) => check_at(program, &exe),
        None => ProgramState::NotInstalled,
    }
}

/// [`check_program`] for a program already found.
pub fn check_at(program: Program, exe: &Path) -> ProgramState {
    let ask = |args: &[&str], limit| -> Result<Finished, AgentError> {
        let mut cmd = command(exe);
        cmd.args(args);
        match run(&mut cmd, Reach::Everything, limit, &AtomicBool::new(false)) {
            Ok(Some(done)) => Ok(done),
            Ok(None) => Err(program.error(
                ErrorKind::ProgramStopped,
                format!("`{}` did not answer", args.join(" ")),
            )),
            Err(e) => Err(program.error(ErrorKind::ProgramStopped, e.to_string())),
        }
    };
    let version = match ask(&["--version"], VERSION_LIMIT) {
        Ok(done) => done,
        Err(e) => return ProgramState::Failed(e),
    };
    let Some(found) = parse_version(&version.out) else {
        let what = format!(
            "`--version` ended with {:?}: {}\n{}",
            version.code, version.out, version.err
        );
        return ProgramState::Failed(program.error(ErrorKind::ProgramStopped, what));
    };
    if found < program.oldest() {
        return ProgramState::TooOld {
            found: found.map(|n| n.to_string()).join("."),
        };
    }
    let args: &[&str] = match program {
        Program::ClaudeCode => &["auth", "status"],
        Program::Codex => &["login", "status"],
    };
    match ask(args, STATUS_LIMIT) {
        Ok(done) => match program {
            Program::ClaudeCode => match claude::state(&done) {
                // Not a plan. Ask again the way a reply runs, without its settings files.
                ProgramState::Ready { plan: None } => {
                    match ask(&["--restricted", "auth", "status"], STATUS_LIMIT) {
                        Ok(done) => match claude::state(&done) {
                            ProgramState::SignedOut => ProgramState::OnlyInItsSettings,
                            ProgramState::Failed(_) => ProgramState::Ready { plan: None },
                            // What replies will really use, which may be a plan.
                            state => state,
                        },
                        Err(_) => ProgramState::Ready { plan: None },
                    }
                }
                state => state,
            },
            Program::Codex => codex::state(&done),
        },
        Err(e) => ProgramState::Failed(e),
    }
}

/// The first `1.2.3` in the text.
fn parse_version(text: &str) -> Option<[u32; 3]> {
    text.split_whitespace().find_map(|word| {
        let mut parts = word.trim_start_matches('v').splitn(3, '.').map(|part| {
            let digits = part.split(|c: char| !c.is_ascii_digit()).next()?;
            digits.parse().ok()
        });
        Some([parts.next()??, parts.next()??, parts.next()??])
    })
}

/// Lets the program sign the person in: it opens its maker's page in the browser and keeps the
/// result to itself. Blocks until that ends (or `cancel`), then says how things stand.
pub fn sign_in(program: Program, cancel: &AtomicBool) -> ProgramState {
    match find_program(program) {
        Some(exe) => sign_in_at(program, &exe, cancel),
        None => ProgramState::NotInstalled,
    }
}

/// [`sign_in`] for a program already found.
pub fn sign_in_at(program: Program, exe: &Path, cancel: &AtomicBool) -> ProgramState {
    let mut cmd = command(exe);
    match program {
        Program::ClaudeCode => cmd.args(["auth", "login"]),
        Program::Codex => cmd.arg("login"),
    };
    // Its output holds a one-time sign-in address: it is not kept, shown or logged.
    match run(&mut cmd, Reach::Itself, SIGN_IN_LIMIT, cancel) {
        Ok(_) => check_at(program, exe),
        Err(e) => ProgramState::Failed(program.error(ErrorKind::ProgramStopped, e.to_string())),
    }
}

/// One reply through a program.
pub struct ProgramTurn<'a> {
    pub program: Program,
    /// Where it is, if it was already found.
    pub exe: Option<PathBuf>,
    /// The program's own name for the model; empty to use its default.
    pub model: &'a str,
    pub system: &'a str,
    pub tools: &'a [ToolDef],
    /// The conversation as `{role, content}` texts, ending with the person's message.
    pub history: &'a [Value],
    /// What the last [`AgentEvent::Session`] of this conversation said.
    pub session: Option<String>,
    /// A private folder for the program to run in; it is created if missing.
    pub dir: &'a Path,
}

/// What a reply waits for.
enum Input {
    /// A line of the program's output.
    Line(String),
    /// The program's output ended.
    Closed,
    /// The program asks for one of the game's tools.
    Call {
        name: String,
        input: Value,
        reply: Sender<ToolOutcome>,
    },
}

/// What a line of the program's output meant.
enum Step {
    Go,
    Call {
        name: String,
        input: Value,
        id: Value,
    },
    End(TurnEnd),
}

/// The words of a reply, for our own copy of the conversation.
#[derive(Default)]
struct Said {
    text: String,
    /// Length of what no retry can take back.
    kept: usize,
}

impl Said {
    fn push(&mut self, words: &str, on_event: &mut dyn FnMut(AgentEvent)) {
        self.text.push_str(words);
        on_event(AgentEvent::Text(words.to_string()));
    }

    /// A message is complete; more words start a new paragraph.
    fn keep(&mut self, on_event: &mut dyn FnMut(AgentEvent)) {
        if self.text.len() > self.kept {
            self.text.push_str("\n\n");
            self.kept = self.text.len();
        }
        on_event(AgentEvent::Committed(Vec::new()));
    }

    fn retry(&mut self, wait: Duration, error: AgentError, on_event: &mut dyn FnMut(AgentEvent)) {
        self.text.truncate(self.kept);
        on_event(AgentEvent::AttemptReset);
        on_event(AgentEvent::Retrying { wait, error });
    }

    fn finish(&self, on_event: &mut dyn FnMut(AgentEvent)) {
        let text = self.text.trim();
        if !text.is_empty() {
            let message = json!({"role": "assistant", "content": text});
            on_event(AgentEvent::Committed(vec![message]));
        }
    }
}

/// How a program is started and what it says. One implementation per program.
trait Driver {
    fn line(&mut self, line: &Value, on_event: &mut dyn FnMut(AgentEvent)) -> Step;
    /// Whether it proved that it only has the game's tools. Until then none of them runs.
    fn ready(&self) -> bool;
    fn proc(&self) -> &Proc;
    /// Answers a [`Step::Call`].
    fn answer(&mut self, id: Value, outcome: &ToolOutcome);
    /// The program ended without saying how the reply went.
    fn closed(&mut self) -> AgentError;
}

/// Runs one reply to the end, like [`crate::run_turn`]. The program never outlives the call.
pub fn run_program_turn(
    turn: ProgramTurn,
    host: &mut dyn ToolHost,
    on_event: &mut dyn FnMut(AgentEvent),
    cancel: &AtomicBool,
) -> TurnEnd {
    let program = turn.program;
    let Some(exe) = turn.exe.clone().or_else(|| find_program(program)) else {
        return TurnEnd::Failed(program.error(ErrorKind::ProgramMissing, "not found"));
    };
    if let Err(e) = private_dir(turn.dir) {
        return TurnEnd::Failed(program.error(ErrorKind::Other, e.to_string()));
    }
    match program {
        Program::Codex => run_driver(
            program,
            &mut |tx| codex::start(&turn, &exe, tx),
            host,
            on_event,
            cancel,
            SILENCE_LIMITS,
        ),
        Program::ClaudeCode => {
            let session = turn.session.clone();
            let mut start = |session: Option<String>| {
                run_driver(
                    program,
                    &mut |tx| claude::start(&turn, &exe, session.clone(), tx),
                    host,
                    on_event,
                    cancel,
                    SILENCE_LIMITS,
                )
            };
            match start(session) {
                // Claude Code no longer has that conversation: tell it again from our side.
                TurnEnd::Failed(e) if e.kind == ErrorKind::SessionLost => start(None),
                end => end,
            }
        }
    }
}

type Start<'a> = &'a mut dyn FnMut(Sender<Input>) -> Result<Box<dyn Driver>, AgentError>;

fn run_driver(
    program: Program,
    start: Start,
    host: &mut dyn ToolHost,
    on_event: &mut dyn FnMut(AgentEvent),
    cancel: &AtomicBool,
    silence: [Duration; 2],
) -> TurnEnd {
    let (tx, rx) = mpsc::channel();
    let mut driver = match start(tx) {
        Ok(driver) => driver,
        Err(e) => return TurnEnd::Failed(e),
    };
    let mut calls = 0;
    let mut use_tool = |name: String, input: Value, on_event: &mut dyn FnMut(AgentEvent)| {
        if calls >= MAX_TOOL_CALLS {
            return None;
        }
        calls += 1;
        let outcome = host.call(&name, &input);
        on_event(AgentEvent::ToolUsed {
            name,
            input,
            outcome: outcome.clone(),
        });
        // Nothing to keep yet, but what was shown so far stays.
        on_event(AgentEvent::Committed(Vec::new()));
        Some(outcome)
    };
    let mut early_calls = VecDeque::new();
    let (mut heard, mut limit) = (Instant::now(), silence[0]);
    loop {
        if cancel.load(Ordering::SeqCst) {
            return TurnEnd::Cancelled;
        }
        let next = match early_calls.pop_front() {
            Some(call) if driver.ready() => Ok(call),
            Some(call) => {
                early_calls.push_front(call);
                rx.recv_timeout(Duration::from_millis(50))
            }
            None => rx.recv_timeout(Duration::from_millis(50)),
        };
        if next.is_err() {
            // It ended, but something it started still holds its output.
            if heard.elapsed() > OUTPUT_PATIENCE && driver.proc().wait(Duration::ZERO).is_some() {
                return TurnEnd::Failed(driver.closed());
            }
            if heard.elapsed() > limit {
                let what = format!("it said nothing for {} s", limit.as_secs());
                return TurnEnd::Failed(program.error(ErrorKind::ProgramStopped, what));
            }
        } else {
            heard = Instant::now();
        }
        let step = match next {
            Err(RecvTimeoutError::Timeout) => continue,
            Ok(Input::Closed) | Err(RecvTimeoutError::Disconnected) => {
                return TurnEnd::Failed(driver.closed())
            }
            Ok(call @ Input::Call { .. }) if !driver.ready() => {
                early_calls.push_back(call);
                continue;
            }
            Ok(Input::Line(line)) => match serde_json::from_str::<Value>(&line) {
                Ok(value) => {
                    limit = silence[1];
                    driver.line(&value, on_event)
                }
                // Programs may print a notice before their first message.
                Err(_) => Step::Go,
            },
            Ok(Input::Call { name, input, reply }) => {
                let outcome = use_tool(name, input, on_event);
                heard = Instant::now();
                let too_many = outcome.is_none();
                let _ = reply.send(outcome.unwrap_or_else(|| error_outcome(STEP_LIMIT_TEXT)));
                if too_many {
                    return TurnEnd::StepLimit;
                }
                continue;
            }
        };
        match step {
            Step::Go => {}
            Step::End(end) => return end,
            Step::Call { name, input, id } => match use_tool(name, input, on_event) {
                Some(outcome) => {
                    driver.answer(id, &outcome);
                    heard = Instant::now();
                }
                None => return TurnEnd::StepLimit,
            },
        }
    }
}

/// Starts `cmd` with its output going to `tx`.
fn start_proc(program: Program, cmd: &mut Command, tx: Sender<Input>) -> Result<Proc, AgentError> {
    Proc::start(cmd, Reach::Everything, move |line| {
        let _ = tx.send(line.map_or(Input::Closed, Input::Line));
    })
    .map_err(|e| {
        let kind = match e.kind() {
            std::io::ErrorKind::NotFound => ErrorKind::ProgramMissing,
            _ => ErrorKind::ProgramStopped,
        };
        program.error(kind, e.to_string())
    })
}

/// Creates the folder, readable only by this person where the system has such a thing.
fn private_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    std::fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    Ok(())
}

/// The message to send when the program has no memory of the conversation: the whole of it, or
/// just the person's message when that is all there is.
fn whole_conversation(history: &[Value]) -> String {
    let text = |m: &Value| m["content"].as_str().unwrap_or_default().to_string();
    let Some((last, before)) = history.split_last() else {
        return String::new();
    };
    if before.is_empty() {
        return text(last);
    }
    let told: Vec<Value> = before
        .iter()
        .map(|m| json!({"role": m["role"], "text": text(m)}))
        .collect();
    format!(
        "[Orbit Engine note: the conversation so far, oldest first. The scene may have changed \
         since: read it again.]\n{}\n\n[The person's new message]\n{}",
        Value::Array(told),
        text(last)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_read_and_compared() {
        assert_eq!(parse_version("2.1.354 (Claude Code)"), Some([2, 1, 354]));
        assert_eq!(
            parse_version("codex-cli 0.180.0-alpha.2"),
            Some([0, 180, 0])
        );
        assert_eq!(parse_version("no version here"), None);
        assert!([2, 1, 99] < Program::ClaudeCode.oldest());
        assert!([2, 2, 0] > Program::ClaudeCode.oldest());
    }

    #[test]
    fn a_relative_path_entry_is_never_searched() {
        assert_eq!(find_in(Program::ClaudeCode, &[PathBuf::from(".")]), None);
        assert!(search_dirs().len() > 5);
    }

    #[test]
    fn secrets_are_hidden_in_details() {
        let text = process::scrub("API key configured - sk-abc123 for ana@example.com ok");
        assert_eq!(text, "API key configured - [hidden] for [hidden] ok");
        let text = process::scrub("Authorization: Bearer abc\nheader Authorization:Bearer x1 end");
        assert_eq!(
            text,
            "Authorization: Bearer [hidden]\nheader Authorization:Bearer [hidden] end"
        );
        let token = "3fa9c07e".repeat(8);
        assert_eq!(process::scrub(&format!("got '{token}'")), "got [hidden]");
        let plain = "unknown option '--strict-mcp-config' in /home/ana/orbit-engine/assistant";
        assert_eq!(process::scrub(plain), plain);
    }

    #[test]
    fn a_program_that_says_nothing_is_ended() {
        let fake = crate::testing::FakeProgram::new("silent").script("turn", "sleep 60000");
        std::fs::create_dir_all(fake.work_dir()).unwrap();
        let turn = ProgramTurn {
            program: Program::Codex,
            exe: None,
            model: "",
            system: "",
            tools: &[],
            history: &[],
            session: None,
            dir: &fake.work_dir(),
        };
        struct NoHost;
        impl ToolHost for NoHost {
            fn call(&mut self, _: &str, _: &Value) -> ToolOutcome {
                unreachable!("it asks for nothing")
            }
        }
        let end = run_driver(
            Program::Codex,
            &mut |tx| codex::start(&turn, &fake.exe(), tx),
            &mut NoHost,
            &mut |_| {},
            &AtomicBool::new(false),
            [Duration::from_millis(200); 2],
        );
        assert!(
            matches!(&end, TurnEnd::Failed(e) if e.kind == ErrorKind::ProgramStopped),
            "{end:?}"
        );
    }
}
