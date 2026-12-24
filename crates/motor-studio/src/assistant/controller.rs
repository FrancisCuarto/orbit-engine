//! The chat: sends the person's message to the AI on a background thread, runs the tools it
//! asks for on the open scene (one undo group per reply) and keeps the conversation.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::thread;

use motor_agent::{
    run_program_turn, run_turn, AgentError, AgentEvent, ErrorKind, Profile, Program, ProgramTurn,
    ProviderKind, RetryPolicy, ToolHost, ToolOutcome, Turn, TurnEnd, CANCELLED_TEXT,
};
use motor_core::World;
use motor_tools::{tool_defs, ToolSet};
use serde_json::Value;

use super::host::{execute_tool, StudioTools};
use super::lines::{action_line, ActionLine};
use super::prompt::{system_prompt, SCENE_CHANGED_NOTE};
use super::settings::{Connection, AUTOMATIC};
use crate::edit::{EditSession, StepTag};
use crate::i18n::{lang, tf, Tr};

const PLAYING_MSG: Tr = Tr(
    "Stop the game (Reset) to ask the assistant for changes",
    "Detén el juego (Reset) para pedirle cambios al asistente",
);
const BUSY_MSG: Tr = Tr(
    "Wait for the reply to finish or press Stop",
    "Espera a que termine la respuesta o pulsa Detener",
);
const STEP_LIMIT_NOTICE: Tr = Tr(
    "I took many steps in a row and stopped so you can check. Tell me if I should go on.",
    "Hice muchos pasos seguidos y paré para que revises. Dime si sigo.",
);
const STOPPED_NOTICE: Tr = Tr("You stopped the reply.", "Detuviste la respuesta.");
const THINKING: Tr = Tr("Thinking…", "Pensando…");
const CRASHED_DETAILS: &str = "the assistant thread ended without a result";

#[derive(Debug, Clone, PartialEq)]
pub enum ChatItem {
    User(String),
    Assistant(AssistantReply),
}

/// One answer of the AI as the person sees it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AssistantReply {
    pub text: String,
    /// What the AI says it is doing (progress notes), in order.
    pub progress: Vec<String>,
    pub actions: Vec<ActionLine>,
    /// The undo step this reply made, if it changed the scene.
    pub tag: StepTag,
    pub changed_scene: bool,
    /// Why the reply ended early, for the person.
    pub notice: Option<String>,
    /// Technical details for "Copiar detalles" (never the key).
    pub details: Option<String>,
    /// The next step is in the Agents tab.
    pub fix_in_agents: bool,
    pub done: bool,
}

enum Msg {
    Event(AgentEvent),
    Tool {
        name: String,
        input: Value,
        reply: Sender<ToolOutcome>,
    },
    End(TurnEnd, Profile),
}

/// The background thread's side of the tools: ask the UI thread and wait for the answer.
struct ChannelHost {
    tx: Sender<Msg>,
}

impl ToolHost for ChannelHost {
    fn call(&mut self, name: &str, input: &Value) -> ToolOutcome {
        let cancelled = || ToolOutcome {
            text: CANCELLED_TEXT.to_string(),
            image_png: None,
            is_error: true,
        };
        let (reply, answer) = mpsc::channel();
        let msg = Msg::Tool {
            name: name.to_string(),
            input: input.clone(),
            reply,
        };
        if self.tx.send(msg).is_err() {
            return cancelled();
        }
        answer.recv().unwrap_or_else(|_| cancelled())
    }
}

/// A reply in progress.
struct Running {
    rx: Receiver<Msg>,
    /// The connection's name, for messages.
    provider: String,
    cancel: Arc<AtomicBool>,
    /// The conversation before this reply's message, to restore after a refusal.
    history_before: Vec<Value>,
    committed_any: bool,
    /// Length of `text` / `progress` already part of committed rounds.
    committed_text: usize,
    committed_progress: usize,
    needs_break: bool,
    new_progress: bool,
    /// Whether this connection takes images; tool images are dropped when it doesn't.
    images: bool,
    /// Set when the reply runs through the person's own program.
    program: Option<Program>,
}

/// The assistant's state for one Studio window.
pub struct Assistant {
    chat: Vec<ChatItem>,
    /// What the provider gets back: committed messages only.
    history: Vec<Value>,
    /// Connection id and model of this conversation.
    current: Option<(String, String)>,
    /// The request profile that worked, per connection and model, for this session.
    profiles: HashMap<(String, String), Profile>,
    /// The scene as the AI last saw it; `None` before the first reply.
    last_seen: Option<World>,
    running: Option<Running>,
    status: Option<String>,
    next_tag: StepTag,
    system: String,
    /// The name of this conversation in the person's program, once it has one.
    session: Option<String>,
    /// Where the person's programs run: a folder of Studio's own, with nothing of theirs.
    program_dir: PathBuf,
    /// A program that stopped working for a reason the Agents tab can fix.
    account_problem: Option<(Program, ErrorKind)>,
}

fn default_program_dir() -> PathBuf {
    // Tests never touch the person's real folders.
    let base = dirs::data_local_dir().filter(|_| !cfg!(test));
    base.unwrap_or_else(std::env::temp_dir)
        .join("OrbitEngine")
        .join("assistant")
}

impl Default for Assistant {
    fn default() -> Self {
        Self::new()
    }
}

impl Assistant {
    pub fn new() -> Self {
        Self {
            chat: Vec::new(),
            history: Vec::new(),
            current: None,
            profiles: HashMap::new(),
            last_seen: None,
            running: None,
            status: None,
            next_tag: 1,
            system: system_prompt(),
            session: None,
            program_dir: default_program_dir(),
            account_problem: None,
        }
    }

    /// What went wrong with an account since the last call, for the Agents tab.
    pub fn take_account_problem(&mut self) -> Option<(Program, ErrorKind)> {
        self.account_problem.take()
    }

    pub fn chat(&self) -> &[ChatItem] {
        &self.chat
    }

    /// A short line on what is happening while a reply runs.
    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    pub fn is_busy(&self) -> bool {
        self.running.is_some()
    }

    pub fn can_send(&self, session: &EditSession) -> Result<(), String> {
        if session.is_play_session() {
            return Err(PLAYING_MSG.get().to_string());
        }
        if self.is_busy() {
            return Err(BUSY_MSG.get().to_string());
        }
        Ok(())
    }

    /// Sends the person's message and starts the reply on a background thread.
    pub fn send(
        &mut self,
        text: &str,
        conn: &Connection,
        key: Option<String>,
        session: &mut EditSession,
    ) -> Result<(), String> {
        self.can_send(session)?;
        let text = text.trim();
        if text.is_empty() {
            return Ok(());
        }
        let model = conn.model.trim().to_string();
        self.select(&conn.id, &model, session);
        self.current = Some((conn.id.clone(), model.clone()));

        let history_before = self.history.clone();
        let scene_changed = self
            .last_seen
            .as_ref()
            .is_some_and(|seen| seen != session.world());
        let message = if scene_changed {
            format!("{SCENE_CHANGED_NOTE}\n\n{text}")
        } else {
            text.to_string()
        };
        let kind = conn.preset.kind();
        match kind {
            ProviderKind::Anthropic => {
                motor_agent::anthropic::push_user_text(&mut self.history, &message)
            }
            ProviderKind::OpenAi => {
                motor_agent::openai::push_user_text(&mut self.history, &message)
            }
        }

        let tag = self.next_tag;
        self.next_tag += 1;
        session.begin_group(tag);
        self.chat.push(ChatItem::User(text.to_string()));
        self.chat.push(ChatItem::Assistant(AssistantReply {
            tag,
            ..AssistantReply::default()
        }));

        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let endpoint = conn.endpoint(key);
        let tools = tool_defs(ToolSet::Assistant {
            images: conn.images,
        });
        let program = conn.preset.program();
        let exe = Some(PathBuf::from(conn.base_url.trim())).filter(|p| p.is_absolute());
        let session_name = self.session.clone();
        let program_dir = self.program_dir.clone();
        let system = self.system.clone();
        let history = self.history.clone();
        let profile = self
            .profiles
            .get(&(conn.id.clone(), model))
            .copied()
            .unwrap_or(Profile::Full);
        let flag = cancel.clone();
        let spawned = thread::Builder::new()
            .name("orbit-engine-assistant".into())
            .spawn(move || {
                let mut host = ChannelHost { tx: tx.clone() };
                let events = tx.clone();
                let mut on_event = |e| {
                    let _ = events.send(Msg::Event(e));
                };
                if let Some(program) = program {
                    let model = endpoint.model.as_str();
                    let turn = ProgramTurn {
                        program,
                        exe,
                        model: if model == AUTOMATIC { "" } else { model },
                        system: &system,
                        tools: &tools,
                        history: &history,
                        session: session_name,
                        dir: &program_dir,
                    };
                    let end = run_program_turn(turn, &mut host, &mut on_event, &flag);
                    let _ = tx.send(Msg::End(end, profile));
                    return;
                }
                let turn = Turn {
                    endpoint: &endpoint,
                    system: &system,
                    tools: &tools,
                    history,
                    profile,
                    retry: RetryPolicy::default(),
                };
                let (end, profile) = run_turn(turn, &mut host, &mut on_event, &flag);
                let _ = tx.send(Msg::End(end, profile));
            });
        self.running = Some(Running {
            rx,
            provider: conn.label.clone(),
            cancel,
            history_before,
            committed_any: false,
            committed_text: 0,
            committed_progress: 0,
            needs_break: false,
            new_progress: true,
            images: conn.images,
            program,
        });
        self.status = Some(THINKING.get().to_string());
        if spawned.is_err() {
            let err = AgentError::new(ErrorKind::Other, &conn.label, "could not start a thread");
            self.finish(TurnEnd::Failed(err), None, session);
        }
        Ok(())
    }

    /// Call every frame: shows what arrived, runs requested tools, closes finished replies.
    pub fn pump(&mut self, session: &mut EditSession, tools: &mut dyn StudioTools) {
        loop {
            let Some(running) = &self.running else {
                return;
            };
            let msg = match running.rx.try_recv() {
                Ok(msg) => msg,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    let err = AgentError::new(ErrorKind::Other, &running.provider, CRASHED_DETAILS);
                    self.finish(TurnEnd::Failed(err), None, session);
                    return;
                }
            };
            match msg {
                Msg::Event(event) => self.on_event(event, session),
                Msg::Tool { name, input, reply } => {
                    let mut outcome = execute_tool(&name, &input, session, tools);
                    if !self.running.as_ref().is_some_and(|r| r.images) {
                        outcome.image_png = None;
                    }
                    let _ = reply.send(outcome);
                }
                Msg::End(end, profile) => {
                    self.finish(end, Some(profile), session);
                    return;
                }
            }
        }
    }

    /// Detener: the reply ends now. Whatever it already changed stays, as one undo step.
    pub fn stop(&mut self, session: &mut EditSession) {
        let Some(running) = &self.running else {
            return;
        };
        running.cancel.store(true, Ordering::SeqCst);
        // Keep what the AI already finished; pending tool requests are dropped unanswered.
        while let Some(Ok(msg)) = self.running.as_ref().map(|r| r.rx.try_recv()) {
            if let Msg::Event(event) = msg {
                if matches!(
                    event,
                    AgentEvent::Committed(_) | AgentEvent::ToolUsed { .. } | AgentEvent::Session(_)
                ) {
                    self.on_event(event, session);
                }
            }
        }
        self.finish(TurnEnd::Cancelled, None, session);
    }

    /// Forgets the conversation (the scene stays as it is).
    pub fn new_conversation(&mut self, session: &mut EditSession) {
        self.stop(session);
        self.chat.clear();
        self.history.clear();
        self.session = None;
        self.last_seen = None;
        self.status = None;
    }

    /// Uses this connection and model from now on. Another model means a new conversation;
    /// returns true when one was started.
    pub fn select(&mut self, conn_id: &str, model: &str, session: &mut EditSession) -> bool {
        let wanted = (conn_id.to_string(), model.trim().to_string());
        let same = self.current.as_ref() == Some(&wanted);
        self.current = Some(wanted);
        if same || self.chat.is_empty() {
            return false;
        }
        self.new_conversation(session);
        true
    }

    /// "Deshacer estos cambios": only while that reply's step is still the latest.
    pub fn undo_reply(&mut self, tag: StepTag, session: &mut EditSession) -> bool {
        !self.is_busy() && session.undo_tagged(tag)
    }

    fn reply_mut(&mut self) -> Option<&mut AssistantReply> {
        match self.chat.last_mut() {
            Some(ChatItem::Assistant(reply)) => Some(reply),
            _ => None,
        }
    }

    fn on_event(&mut self, event: AgentEvent, session: &EditSession) {
        let Some(running) = self.running.as_mut() else {
            return;
        };
        let Some(ChatItem::Assistant(reply)) = self.chat.last_mut() else {
            return;
        };
        match event {
            AgentEvent::Text(text) => {
                if running.needs_break && !reply.text.is_empty() {
                    reply.text.push_str("\n\n");
                }
                running.needs_break = false;
                reply.text.push_str(&text);
                self.status = Some(THINKING.get().to_string());
            }
            AgentEvent::Progress(note) => {
                if running.new_progress || reply.progress.is_empty() {
                    reply.progress.push(String::new());
                    running.new_progress = false;
                }
                if let Some(last) = reply.progress.last_mut() {
                    last.push_str(&note);
                }
                self.status = Some(THINKING.get().to_string());
            }
            AgentEvent::AttemptReset => {
                reply.text.truncate(running.committed_text);
                reply.progress.truncate(running.committed_progress);
                running.needs_break = running.committed_text > 0;
                running.new_progress = true;
            }
            AgentEvent::ToolUsed {
                name,
                input,
                outcome,
            } => {
                reply.actions.push(action_line(&name, &input, &outcome));
                running.new_progress = true;
                self.status = Some(THINKING.get().to_string());
            }
            AgentEvent::Committed(messages) => {
                self.history.extend(messages);
                running.committed_any = true;
                running.committed_text = reply.text.len();
                running.committed_progress = reply.progress.len();
                running.needs_break = !reply.text.is_empty();
                running.new_progress = true;
                self.last_seen = Some(session.world().clone());
            }
            AgentEvent::Session(name) => self.session = Some(name),
            AgentEvent::Retrying { wait, error } => {
                self.status = Some(retry_status(&error, wait));
            }
        }
    }

    /// Closes the reply: one undo step if the scene changed, and a notice when it ended early.
    fn finish(&mut self, end: TurnEnd, profile: Option<Profile>, session: &mut EditSession) {
        let Some(running) = self.running.take() else {
            return;
        };
        running.cancel.store(true, Ordering::SeqCst);
        let changed = session.end_group();
        if let (Some(profile), Some(current)) = (profile, self.current.clone()) {
            self.profiles.insert(current, profile);
        }
        let (notice, details) = match &end {
            TurnEnd::Done => (None, None),
            TurnEnd::StepLimit => (Some(STEP_LIMIT_NOTICE.get().to_string()), None),
            TurnEnd::Refused => {
                let refused = AgentError::new(ErrorKind::Refused, &running.provider, "refused");
                (Some(refused.user_message(lang())), None)
            }
            TurnEnd::Failed(err) => (
                Some(err.user_message(lang())),
                Some(err.details().to_string()),
            ),
            TurnEnd::Cancelled => (Some(STOPPED_NOTICE.get().to_string()), None),
        };
        if matches!(end, TurnEnd::Refused) && !running.committed_any {
            // Nothing was answered: forget the refused message so rephrasing starts clean.
            self.history = running.history_before;
        }
        // Edits after the last commit (a stopped round) are news to the AI: keep the old
        // snapshot so the next message tells it the scene changed.
        if !matches!(end, TurnEnd::Cancelled) {
            self.last_seen = Some(session.world().clone());
        }
        self.status = None;
        let fix_in_agents = match (&end, running.program) {
            (TurnEnd::Failed(err), Some(program)) => {
                let fixable = matches!(
                    err.kind,
                    ErrorKind::ProgramMissing | ErrorKind::SignedOut | ErrorKind::ProgramTooOld
                );
                if fixable {
                    self.account_problem = Some((program, err.kind));
                }
                fixable
            }
            _ => false,
        };
        if let Some(reply) = self.reply_mut() {
            reply.done = true;
            reply.changed_scene = changed;
            reply.notice = notice;
            reply.details = details;
            reply.fix_in_agents = fix_in_agents;
        }
    }
}

/// What the person reads while a failed request waits to be tried again.
fn retry_status(error: &AgentError, wait: std::time::Duration) -> String {
    let secs = wait.as_secs().max(1);
    let p = &error.provider;
    match error.kind {
        ErrorKind::RateLimited | ErrorKind::Overloaded => {
            tf!(
                "{p} is very busy. Retrying in {secs} s…",
                "{p} está muy ocupado. Reintento en {secs} s…"
            )
        }
        ErrorKind::Network => tf!(
            "Lost the connection to {p}. Retrying in {secs} s…",
            "Se cortó la conexión con {p}. Reintento en {secs} s…"
        ),
        _ => tf!("Retrying in {secs} s…", "Reintento en {secs} s…"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::host::{execute_tool, StudioTools};
    use crate::assistant::lines::{action_line, ActionKind};
    use crate::assistant::prompt::{system_prompt, SCENE_CHANGED_NOTE};
    use crate::assistant::settings::{Connection, Preset};
    use crate::edit::EditSession;
    use motor_agent::testing::{FakeProgram, FakeResponse, FakeServer};
    use motor_agent::ToolOutcome;
    use motor_core::feedback::PIN_FEEDBACK_FILE;
    use motor_core::{parse_dsl, serialize_dsl};
    use serde_json::{json, Value};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    const SCENE: &str = "scene t mode=2d\ne hero @rect(1,1) at(0,2) +dyn +col\n\
                         e floor @rect(20,1) at(0,0) +static +col\n";

    struct FakeTools {
        dir: PathBuf,
        captures: usize,
    }

    impl FakeTools {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("orbit-assistant-ctl-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("assets")).unwrap();
            Self { dir, captures: 0 }
        }
    }

    impl StudioTools for FakeTools {
        fn capture(
            &mut self,
            _world: &motor_core::World,
            _camera: Option<&str>,
        ) -> Result<Vec<u8>, String> {
            self.captures += 1;
            Ok(vec![137, 80, 78, 71])
        }
        fn assets_dir(&self) -> Option<PathBuf> {
            Some(self.dir.join("assets"))
        }
        fn feedback_dir(&self) -> Option<PathBuf> {
            Some(self.dir.clone())
        }
    }

    fn session() -> EditSession {
        EditSession::new(parse_dsl(SCENE).unwrap())
    }

    fn has(session: &EditSession, id: &str) -> bool {
        motor_tools::get_entity(session.world(), &json!({"id": id})).is_ok()
    }

    fn ok(text: &str) -> ToolOutcome {
        ToolOutcome {
            text: text.into(),
            image_png: None,
            is_error: false,
        }
    }

    /// A Chat Completions stream (what a Custom connection speaks).
    fn reply(text: &str, call: Option<(&str, &str, Value)>) -> FakeResponse {
        let mut chunks = Vec::new();
        if !text.is_empty() {
            chunks.push(json!({"choices": [{"index": 0, "delta": {"content": text}}]}));
        }
        let finish = match &call {
            Some((id, name, args)) => {
                chunks.push(json!({"choices": [{"index": 0, "delta": {"tool_calls": [
                    {"index": 0, "id": id, "type": "function",
                        "function": {"name": name, "arguments": args.to_string()}}]}}]}));
                "tool_calls"
            }
            None => "stop",
        };
        chunks.push(json!({"choices": [{"index": 0, "delta": {}, "finish_reason": finish}]}));
        let data: Vec<String> = chunks.iter().map(Value::to_string).collect();
        let mut events: Vec<(&str, &str)> = data.iter().map(|d| ("", d.as_str())).collect();
        events.push(("", "[DONE]"));
        FakeResponse::sse(&events)
    }

    fn connection(server: &FakeServer, model: &str) -> Connection {
        Connection {
            id: "custom-1".into(),
            preset: Preset::Custom,
            label: "Mi servicio".into(),
            base_url: format!("{}/v1", server.base_url()),
            model: model.into(),
            images: false,
        }
    }

    fn wait_idle(a: &mut Assistant, s: &mut EditSession, tools: &mut FakeTools) {
        let start = Instant::now();
        while a.is_busy() {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "reply never ended"
            );
            a.pump(s, tools);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn last_reply(a: &Assistant) -> &AssistantReply {
        match a.chat().last() {
            Some(ChatItem::Assistant(r)) => r,
            other => panic!("expected an assistant reply, got {other:?}"),
        }
    }

    fn request_messages(server: &FakeServer, i: usize) -> Vec<Value> {
        let body: Value = serde_json::from_str(&server.requests()[i].body).unwrap();
        body["messages"].as_array().unwrap().clone()
    }

    #[test]
    fn simulate_does_not_change_the_scene() {
        let mut s = session();
        let mut tools = FakeTools::new("sim");
        let before = serialize_dsl(s.world());
        let out = execute_tool("simulate", &json!({"ticks": 60}), &mut s, &mut tools);
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("sim:"), "{}", out.text);
        assert_eq!(serialize_dsl(s.world()), before);
    }

    #[test]
    fn apply_patch_goes_through_the_group() {
        let mut s = session();
        let mut tools = FakeTools::new("patch");
        let patch = json!({"patch_str": "e coin @circle(0.5) at(3,1)"});
        let outside = execute_tool("apply_patch", &patch, &mut s, &mut tools);
        assert!(outside.is_error, "no group, no change");
        assert!(!has(&s, "coin"));

        s.begin_group(7);
        let inside = execute_tool("apply_patch", &patch, &mut s, &mut tools);
        assert!(!inside.is_error, "{}", inside.text);
        let bad = execute_tool(
            "apply_patch",
            &json!({"patch_str": "e x @nope"}),
            &mut s,
            &mut tools,
        );
        assert!(
            bad.is_error && bad.text.starts_with("patch error"),
            "{}",
            bad.text
        );
        assert!(s.end_group());
        assert_eq!(s.last_step_tag(), Some(7));
        assert!(s.undo());
        assert!(!has(&s, "coin"));
    }

    #[test]
    fn assets_and_notes_come_from_the_scene_folder_and_are_never_cleared() {
        let mut s = session();
        let mut tools = FakeTools::new("notes");
        std::fs::write(tools.dir.join("assets").join("hero.png"), b"not really").unwrap();
        let pins = tools.dir.join(PIN_FEEDBACK_FILE);
        std::fs::write(
            &pins,
            r#"[{"entity_id":"hero","pos":[0,2,0],"note":"más alto"}]"#,
        )
        .unwrap();

        let assets = execute_tool("list_assets", &json!({}), &mut s, &mut tools);
        assert!(assets.text.contains("hero.png"), "{}", assets.text);
        for _ in 0..2 {
            let notes = execute_tool("get_feedback", &json!({"clear": true}), &mut s, &mut tools);
            assert!(notes.text.contains("más alto"), "{}", notes.text);
        }
        assert!(pins.exists(), "notes are never deleted");

        let capture = execute_tool("capture_frame", &json!({}), &mut s, &mut tools);
        assert_eq!(capture.image_png, Some(vec![137, 80, 78, 71]));
        assert_eq!(tools.captures, 1);
    }

    #[test]
    fn make_model_needs_a_saved_scene() {
        struct Unsaved;
        impl StudioTools for Unsaved {
            fn capture(
                &mut self,
                _world: &motor_core::World,
                _camera: Option<&str>,
            ) -> Result<Vec<u8>, String> {
                Err("no".into())
            }
            fn assets_dir(&self) -> Option<PathBuf> {
                None
            }
            fn feedback_dir(&self) -> Option<PathBuf> {
                None
            }
        }
        let mut s = session();
        let out = execute_tool(
            "make_model",
            &json!({"name": "casa", "code": "x = box(1,1,1)"}),
            &mut s,
            &mut Unsaved,
        );
        assert!(out.is_error);
        assert!(out.text.contains("saved"), "{}", out.text);
    }

    #[test]
    fn make_model_checks_names_inside_the_assets_folder() {
        let mut s = session();
        let mut tools = FakeTools::new("make_model");
        let out = execute_tool(
            "make_model",
            &json!({"name": "../fuera", "code": "x = box(1,1,1)"}),
            &mut s,
            &mut tools,
        );
        assert!(out.is_error);
        assert!(out.text.contains("invalid model name"), "{}", out.text);
    }

    #[test]
    fn action_lines_are_plain_spanish() {
        let patch = json!({"patch_str": "e coin2 @circle(0.5) at(1,1)\np hero at(2,0)\nd :bat"});
        let line = action_line("apply_patch", &patch, &ok("ok"));
        assert_eq!(
            line.text,
            "Cambió la escena: coin2, hero, borró el elemento bat"
        );
        assert_eq!(line.kind, ActionKind::Change);

        let failed = ToolOutcome {
            text: "patch error: unknown shape".into(),
            image_png: None,
            is_error: true,
        };
        let line = action_line("apply_patch", &patch, &failed);
        assert_eq!(line.text, "Un cambio no funcionó; la IA lo corrige");
        assert_eq!(line.kind, ActionKind::Problem);

        let won = ok("sim: +120 ticks (tick=80, dt=0.0167) status=won events(1): gameover(won)");
        assert_eq!(
            action_line("simulate", &json!({"ticks": 120}), &won).text,
            "Probó el nivel: se gana"
        );
        let lost = ok("sim: +120 ticks (tick=80, dt=0.0167) status=lost events(0): none");
        assert_eq!(
            action_line("simulate", &json!({}), &lost).text,
            "Probó el nivel: se pierde"
        );
        let open = ok("sim: +60 ticks (tick=60, dt=0.0167) status=playing events(0): none");
        assert_eq!(
            action_line("simulate", &json!({}), &open).text,
            "Probó el nivel: no termina"
        );
        assert_eq!(
            action_line("get_feedback", &json!({}), &ok("")).text,
            "Leyó tus notas"
        );
        let made = action_line(
            "make_model",
            &json!({"name": "casa", "code": "x"}),
            &ok("saved"),
        );
        assert_eq!(made.text, "Creó el modelo 3D casa");
        assert_eq!(made.kind, ActionKind::Change);
        let help = action_line("make_model", &json!({"name": "casa"}), &ok("reference"));
        assert_eq!(help.kind, ActionKind::Read);
        let bad = ToolOutcome {
            text: "Sculta could not build the model".into(),
            image_png: None,
            is_error: true,
        };
        assert_eq!(
            action_line("make_model", &json!({"name": "casa"}), &bad).text,
            "Un modelo 3D no salió; la IA lo corrige"
        );
        let looked = action_line("get_entity", &json!({"id": "hero"}), &ok(""));
        assert_eq!(looked.text, "Miró hero");
        assert_eq!(looked.kind, ActionKind::Read);
    }

    #[test]
    fn a_reply_through_a_fake_provider_is_one_undo_step() {
        let server = FakeServer::start(vec![
            reply(
                "",
                Some((
                    "call_1",
                    "apply_patch",
                    json!({"patch_str": "e enemy @rect(1,1) at(3,0)"}),
                )),
            ),
            reply(
                "",
                Some((
                    "call_2",
                    "apply_patch",
                    json!({"patch_str": "p enemy at(4,0)"}),
                )),
            ),
            reply("Listo: agregué un enemigo.", None),
        ]);
        let conn = connection(&server, "test-model");
        let mut a = Assistant::new();
        let mut s = session();
        let mut tools = FakeTools::new("reply");
        a.send("Agrega un enemigo", &conn, None, &mut s).unwrap();
        assert!(a.is_busy());
        assert!(s.is_grouping());
        wait_idle(&mut a, &mut s, &mut tools);

        assert!(!s.is_grouping());
        assert!(has(&s, "enemy"));
        let r = last_reply(&a);
        assert!(r.done && r.changed_scene);
        assert_eq!(r.text, "Listo: agregué un enemigo.");
        assert_eq!(r.actions.len(), 2);
        assert_eq!(r.actions[0].text, "Cambió la escena: enemy");
        assert!(r.notice.is_none());
        assert_eq!(s.last_step_tag(), Some(r.tag));

        assert!(s.undo(), "the whole reply is one step");
        assert!(!has(&s, "enemy"));
        assert!(!s.undo(), "nothing before it");
        assert!(matches!(&a.chat()[0], ChatItem::User(t) if t == "Agrega un enemigo"));
    }

    #[test]
    fn undo_reply_only_undoes_the_latest_step() {
        let server = FakeServer::start(vec![
            reply(
                "",
                Some((
                    "call_1",
                    "apply_patch",
                    json!({"patch_str": "e enemy @rect(1,1) at(3,0)"}),
                )),
            ),
            reply("Listo.", None),
        ]);
        let conn = connection(&server, "test-model");
        let mut a = Assistant::new();
        let mut s = session();
        let mut tools = FakeTools::new("undo-reply");
        a.send("Agrega un enemigo", &conn, None, &mut s).unwrap();
        wait_idle(&mut a, &mut s, &mut tools);
        let tag = last_reply(&a).tag;

        s.apply("e box @rect(1,1) at(6,0)").unwrap();
        assert!(!a.undo_reply(tag, &mut s), "a manual edit came after it");
        assert!(s.undo());
        assert!(a.undo_reply(tag, &mut s));
        assert!(!has(&s, "enemy"));
    }

    #[test]
    fn stop_ends_the_turn_immediately_and_keeps_the_scene_consistent() {
        let mut slow = reply("Tarde", None);
        slow.chunk_delay = Duration::from_secs(10);
        let server = FakeServer::start(vec![slow]);
        let conn = connection(&server, "test-model");
        let mut a = Assistant::new();
        let mut s = session();
        let mut tools = FakeTools::new("stop");
        a.send("Agrega un enemigo", &conn, None, &mut s).unwrap();
        a.pump(&mut s, &mut tools);

        let started = Instant::now();
        a.stop(&mut s);
        assert!(started.elapsed() < Duration::from_millis(100));
        assert!(!a.is_busy());
        assert!(!s.is_grouping());
        assert!(s.can_undo() || !s.is_dirty(), "manual editing works again");
        let r = last_reply(&a);
        assert!(r.done && !r.changed_scene);
        assert!(r.notice.is_some());

        // The conversation can go on.
        let server2 = FakeServer::start(vec![reply("Sí, aquí estoy.", None)]);
        let conn2 = Connection {
            base_url: format!("{}/v1", server2.base_url()),
            ..conn
        };
        a.send("¿Sigues?", &conn2, None, &mut s).unwrap();
        wait_idle(&mut a, &mut s, &mut tools);
        assert_eq!(last_reply(&a).text, "Sí, aquí estoy.");
        let messages = request_messages(&server2, 0);
        let roles: Vec<&str> = messages
            .iter()
            .map(|m| m["role"].as_str().unwrap())
            .collect();
        assert_eq!(roles, ["system", "user"]);
        let text = messages[1]["content"].as_str().unwrap();
        assert!(
            text.contains("Agrega un enemigo") && text.ends_with("¿Sigues?"),
            "{text}"
        );
    }

    #[test]
    fn sending_is_refused_during_play() {
        let server = FakeServer::start(vec![]);
        let conn = connection(&server, "test-model");
        let mut a = Assistant::new();
        let mut s = session();
        s.start_play();
        let msg = "Detén el juego (Reset) para pedirle cambios al asistente";
        assert_eq!(a.can_send(&s), Err(msg.to_string()));
        assert_eq!(a.send("hola", &conn, None, &mut s), Err(msg.to_string()));
        assert!(a.chat().is_empty());
        assert!(!s.is_grouping());
        assert!(server.requests().is_empty());
    }

    #[test]
    fn scene_change_note_is_added_after_manual_edits() {
        let server = FakeServer::start(vec![reply("Hola.", None), reply("Visto.", None)]);
        let conn = connection(&server, "test-model");
        let mut a = Assistant::new();
        let mut s = session();
        let mut tools = FakeTools::new("note");
        a.send("Hola", &conn, None, &mut s).unwrap();
        wait_idle(&mut a, &mut s, &mut tools);
        s.apply("e box @rect(1,1) at(6,0)").unwrap();
        a.send("¿Qué cambió?", &conn, None, &mut s).unwrap();
        wait_idle(&mut a, &mut s, &mut tools);

        let first = request_messages(&server, 0);
        assert_eq!(first[1]["content"], "Hola");
        let second = request_messages(&server, 1);
        let last = second.last().unwrap()["content"].as_str().unwrap();
        assert!(last.starts_with(SCENE_CHANGED_NOTE), "{last}");
        assert!(last.ends_with("¿Qué cambió?"));
        assert!(matches!(&a.chat()[2], ChatItem::User(t) if t == "¿Qué cambió?"));
    }

    #[test]
    fn choosing_another_model_starts_a_new_conversation() {
        let server = FakeServer::start(vec![reply("Hola.", None)]);
        let conn = connection(&server, "test-model");
        let mut a = Assistant::new();
        let mut s = session();
        let mut tools = FakeTools::new("select");
        assert!(
            !a.select("custom-1", "test-model", &mut s),
            "empty chat: nothing to restart"
        );
        a.send("Hola", &conn, None, &mut s).unwrap();
        wait_idle(&mut a, &mut s, &mut tools);
        assert_eq!(a.chat().len(), 2);

        assert!(!a.select("custom-1", "test-model", &mut s));
        assert_eq!(a.chat().len(), 2);
        assert!(a.select("custom-1", "otro-modelo", &mut s));
        assert!(a.chat().is_empty());
    }

    #[test]
    fn retry_status_says_it_will_try_again() {
        let busy = AgentError::new(ErrorKind::Overloaded, "Claude", "529");
        assert_eq!(
            retry_status(&busy, Duration::from_secs(8)),
            "Claude está muy ocupado. Reintento en 8 s…"
        );
        let offline = AgentError::new(ErrorKind::Network, "Ollama", "refused");
        assert_eq!(
            retry_status(&offline, Duration::from_millis(300)),
            "Se cortó la conexión con Ollama. Reintento en 1 s…"
        );
    }

    #[test]
    fn a_refused_message_is_forgotten() {
        let refused = {
            let chunk = json!({"choices": [{"index": 0, "delta": {},
                "finish_reason": "content_filter"}]})
            .to_string();
            FakeResponse::sse(&[("", chunk.as_str()), ("", "[DONE]")])
        };
        let server = FakeServer::start(vec![refused, reply("Claro.", None)]);
        let conn = connection(&server, "test-model");
        let mut a = Assistant::new();
        let mut s = session();
        let mut tools = FakeTools::new("refused");
        a.send("Algo que no quiere", &conn, None, &mut s).unwrap();
        wait_idle(&mut a, &mut s, &mut tools);
        assert_eq!(
            last_reply(&a).notice.as_deref(),
            Some("La IA no quiso hacer esto. Prueba a pedirlo de otra forma.")
        );
        a.send("Otra cosa", &conn, None, &mut s).unwrap();
        wait_idle(&mut a, &mut s, &mut tools);
        let messages = request_messages(&server, 1);
        assert_eq!(messages.last().unwrap()["content"], "Otra cosa");
    }

    // --- Through the person's own program -----------------------------------------------------

    const INIT: &str = r#"out {"type":"system","subtype":"init","tools":["mcp__orbit__apply_patch"],"mcp_servers":[{"name":"orbit"}]}"#;

    fn says(words: &str) -> String {
        let event = json!({"type": "stream_event", "session_id": "s1", "event":
            {"type": "content_block_delta", "delta": {"type": "text_delta", "text": words}}});
        format!("out {event}")
    }

    fn patches(id: u32, patch: &str) -> String {
        let call = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": "apply_patch", "arguments": {"patch_str": patch}}});
        format!("rpc ok {call}")
    }

    fn done() -> String {
        r#"out {"type":"result","is_error":false,"session_id":"s1","result":""}"#.into()
    }

    fn account(fake: &FakeProgram) -> (Assistant, Connection) {
        let mut conn = Connection::account(Program::ClaudeCode);
        conn.base_url = fake.exe().display().to_string();
        let mut a = Assistant::new();
        a.program_dir = fake.work_dir();
        (a, conn)
    }

    #[test]
    fn an_account_reply_edits_the_open_scene_as_one_undo_step() {
        let script = [
            "stdin",
            INIT,
            &patches(1, "e enemy @rect(1,1) at(3,0)"),
            &patches(2, "p enemy at(4,0)"),
            &says("Listo."),
            &done(),
        ]
        .join("\n");
        let fake = FakeProgram::new("studio-reply")
            .script("turn", &script)
            .script("turn2", &["stdin", INIT, &says("Sí."), &done()].join("\n"));
        let (mut a, conn) = account(&fake);
        let mut s = session();
        let mut tools = FakeTools::new("account-reply");
        // Not saved anywhere: the program works on what is open.
        s.apply("e box @rect(1,1) at(6,0)").unwrap();
        a.send("Agrega un enemigo", &conn, None, &mut s).unwrap();
        assert!(s.is_grouping());
        wait_idle(&mut a, &mut s, &mut tools);

        let r = last_reply(&a).clone();
        assert!(r.done && r.changed_scene && r.notice.is_none(), "{r:?}");
        assert_eq!(r.text, "Listo.");
        assert_eq!(r.actions.len(), 2);
        assert_eq!(r.actions[0].text, "Cambió la escena: enemy");
        assert!(has(&s, "enemy") && has(&s, "box"));

        // Same conversation, by its name in the program, with the note about manual edits.
        assert!(a.undo_reply(r.tag, &mut s));
        assert!(!has(&s, "enemy") && has(&s, "box"));
        a.send("¿Sigues?", &conn, None, &mut s).unwrap();
        wait_idle(&mut a, &mut s, &mut tools);
        let log = fake.log();
        let second = log.split("args: ").nth(2).unwrap();
        assert!(second.contains("--resume|s1"), "{second}");
        assert!(second.contains(SCENE_CHANGED_NOTE), "{second}");
        assert!(!second.contains("Agrega un enemigo"), "{second}");

        a.new_conversation(&mut s);
        a.send("Hola", &conn, None, &mut s).unwrap();
        wait_idle(&mut a, &mut s, &mut tools);
        let log = fake.log();
        let third = log.split("args: ").nth(3).unwrap();
        assert!(!third.contains("--resume"), "{third}");
    }

    #[test]
    fn stopping_an_account_reply_keeps_what_it_did_and_leaves_nothing_running() {
        let script = [
            "stdin",
            "linger",
            INIT,
            &patches(1, "e enemy @rect(1,1) at(3,0)"),
            &says("Sigo"),
            "sleep 60000",
        ]
        .join("\n");
        let fake = FakeProgram::new("studio-stop").script("turn", &script);
        let (mut a, conn) = account(&fake);
        let mut s = session();
        let mut tools = FakeTools::new("account-stop");
        a.send("Agrega un enemigo", &conn, None, &mut s).unwrap();
        let start = Instant::now();
        while !matches!(a.chat().last(), Some(ChatItem::Assistant(r)) if !r.text.is_empty()) {
            assert!(start.elapsed() < Duration::from_secs(10), "no words");
            a.pump(&mut s, &mut tools);
            std::thread::sleep(Duration::from_millis(5));
        }
        let stopping = Instant::now();
        a.stop(&mut s);
        assert!(
            stopping.elapsed() < Duration::from_millis(100),
            "Studio never waits"
        );
        assert!(!a.is_busy() && !s.is_grouping());
        assert!(has(&s, "enemy"));
        std::thread::sleep(Duration::from_millis(400));
        assert!(!fake.left_something_running());
        assert!(s.undo());
        assert!(!has(&s, "enemy"));
    }

    #[test]
    fn a_signed_out_account_says_where_to_fix_it() {
        let script = [
            "stdin",
            INIT,
            r#"out {"type":"assistant","error":"authentication_failed","message":{"content":[{"type":"text","text":"Login expired"}]}}"#,
            r#"out {"type":"result","is_error":true,"result":"Login expired"}"#,
        ]
        .join("\n");
        let fake = FakeProgram::new("studio-signed-out").script("turn", &script);
        let (mut a, conn) = account(&fake);
        let mut s = session();
        let mut tools = FakeTools::new("account-signed-out");
        a.send("Hola", &conn, None, &mut s).unwrap();
        wait_idle(&mut a, &mut s, &mut tools);
        let r = last_reply(&a);
        assert_eq!(
            r.notice.as_deref(),
            Some("Tu sesión de Claude Code terminó. Abre Agentes e inicia sesión otra vez.")
        );
        assert!(r.fix_in_agents);
        let problem = Some((Program::ClaudeCode, ErrorKind::SignedOut));
        assert_eq!(a.take_account_problem(), problem);
        assert_eq!(a.take_account_problem(), None);
    }

    #[test]
    fn system_prompt_contains_the_dsl_reference_and_rules() {
        let prompt = system_prompt();
        assert!(prompt.contains("Orbit Engine"));
        assert!(prompt.contains(include_str!("../../../../docs/dsl-spec.md")));
        for rule in ["get_dsl_slice", "apply_patch", "simulate", "language"] {
            assert!(prompt.contains(rule), "missing {rule}");
        }
        assert!(SCENE_CHANGED_NOTE.is_ascii(), "the note is English");
        let _ = Path::new("");
    }
}
