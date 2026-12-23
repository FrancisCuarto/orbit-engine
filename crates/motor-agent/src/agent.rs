//! One reply: ask the model, run the tools it asks for, repeat until it answers in words.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use motor_tools::ToolDef;
use serde_json::Value;

use crate::{
    anthropic, check_url, http_agent, is_local_url, openai, retry_delay, transport_error,
    AgentError, ErrorKind, Profile, RetryPolicy, SseReader, StreamDelta, StreamResult, ToolOutcome,
};

/// Most tools one reply may use before it stops for the person to check.
pub const MAX_TOOL_CALLS: usize = 40;
/// Answer to the calls past [`MAX_TOOL_CALLS`].
pub const STEP_LIMIT_TEXT: &str = "Stopped: too many steps in a row";
/// Answer to the calls left when the person presses Detener.
pub const CANCELLED_TEXT: &str = "cancelled by the person";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    /// Anthropic Messages.
    Anthropic,
    /// OpenAI Chat Completions and compatible services.
    OpenAi,
}

/// Where and how to reach a model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub kind: ProviderKind,
    /// Name shown to the person in messages ("Claude", "Ollama", …).
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub key: Option<String>,
}

/// Runs a game tool. Studio implements it on the UI thread, inside the reply's undo group.
pub trait ToolHost {
    fn call(&mut self, name: &str, input: &Value) -> ToolOutcome;
}

#[derive(Debug, Clone)]
pub enum AgentEvent {
    Text(String),
    Progress(String),
    /// The attempt failed after showing some text: forget what this attempt showed.
    AttemptReset,
    ToolUsed {
        name: String,
        input: Value,
        outcome: ToolOutcome,
    },
    /// Messages to append to the conversation, always a complete round.
    Committed(Vec<Value>),
    Retrying {
        wait: Duration,
        error: AgentError,
    },
    /// The program keeps the conversation under this name; the next reply can go on with it.
    Session(String),
}

#[derive(Debug, Clone)]
pub enum TurnEnd {
    Done,
    StepLimit,
    Refused,
    Failed(AgentError),
    Cancelled,
}

pub struct Turn<'a> {
    pub endpoint: &'a Endpoint,
    pub system: &'a str,
    pub tools: &'a [ToolDef],
    /// The conversation so far, ending with the person's message.
    pub history: Vec<Value>,
    pub profile: Profile,
    pub retry: RetryPolicy,
}

/// Runs one reply to the end. Returns how it ended and the profile that worked, so the next
/// reply can start with it.
pub fn run_turn(
    turn: Turn,
    host: &mut dyn ToolHost,
    on_event: &mut dyn FnMut(AgentEvent),
    cancel: &AtomicBool,
) -> (TurnEnd, Profile) {
    let ep = turn.endpoint;
    let key = ep.key.as_deref().unwrap_or("");
    let mut profile = turn.profile;
    if let Err(e) = check_url(&ep.base_url, &ep.provider) {
        return (TurnEnd::Failed(e.redact(key)), profile);
    }
    let mut session = Session {
        ep,
        key,
        local: is_local_url(&ep.base_url),
        agent: http_agent(),
        system: turn.system,
        tools: turn.tools,
        retry: turn.retry,
        cancel,
    };
    let mut history = turn.history;
    let mut calls_used = 0usize;

    loop {
        let reply = match session.fetch(&history, &mut profile, on_event) {
            Ok(reply) => reply,
            Err(end) => return (end, profile),
        };
        if matches!(reply.stop_reason.as_str(), "refusal" | "content_filter") {
            return (TurnEnd::Refused, profile);
        }
        let truncated = matches!(reply.stop_reason.as_str(), "max_tokens" | "length");
        if reply.tool_calls.is_empty() {
            if has_content(&reply.message) {
                on_event(AgentEvent::Committed(vec![reply.message]));
            }
            return (TurnEnd::Done, profile);
        }
        if truncated {
            let err = AgentError::new(
                ErrorKind::Truncated,
                &ep.provider,
                "the reply was cut off at the token limit while asking for tools",
            );
            return (TurnEnd::Failed(err), profile);
        }

        let mut outcomes = Vec::with_capacity(reply.tool_calls.len());
        let mut hit_limit = false;
        let mut cancelled = false;
        for call in &reply.tool_calls {
            cancelled = cancelled || cancel.load(Ordering::SeqCst);
            let outcome = if cancelled {
                error_outcome(CANCELLED_TEXT)
            } else if calls_used >= MAX_TOOL_CALLS {
                hit_limit = true;
                error_outcome(STEP_LIMIT_TEXT)
            } else {
                calls_used += 1;
                let (input, outcome) = match &call.input {
                    Ok(input) => (input.clone(), host.call(&call.name, input)),
                    Err(raw) => (
                        Value::String(raw.clone()),
                        error_outcome(&format!(
                            "INVALID_INPUT: the arguments are not a valid JSON object: {raw}"
                        )),
                    ),
                };
                on_event(AgentEvent::ToolUsed {
                    name: call.name.clone(),
                    input,
                    outcome: outcome.clone(),
                });
                outcome
            };
            outcomes.push((call.id.clone(), outcome));
        }

        let mut round = vec![reply.message];
        match ep.kind {
            ProviderKind::Anthropic => round.push(anthropic::tool_results(&outcomes)),
            ProviderKind::OpenAi => round.extend(openai::tool_results(&outcomes)),
        }
        history.extend(round.iter().cloned());
        on_event(AgentEvent::Committed(round));
        if cancelled || cancel.load(Ordering::SeqCst) {
            return (TurnEnd::Cancelled, profile);
        }
        if hit_limit {
            return (TurnEnd::StepLimit, profile);
        }
    }
}

pub(crate) fn error_outcome(text: &str) -> ToolOutcome {
    ToolOutcome {
        text: text.to_string(),
        image_png: None,
        is_error: true,
    }
}

/// A message worth keeping: some content in either format.
fn has_content(message: &Value) -> bool {
    match &message["content"] {
        Value::Array(items) => !items.is_empty(),
        Value::String(text) => !text.trim().is_empty(),
        _ => false,
    }
}

struct Session<'a> {
    ep: &'a Endpoint,
    key: &'a str,
    local: bool,
    agent: ureq::Agent,
    system: &'a str,
    tools: &'a [ToolDef],
    retry: RetryPolicy,
    cancel: &'a AtomicBool,
}

impl Session<'_> {
    /// One model response, retried on passing failures. An Anthropic full request that the
    /// API rejects as invalid is repeated once with the basic profile.
    fn fetch(
        &mut self,
        history: &[Value],
        profile: &mut Profile,
        on_event: &mut dyn FnMut(AgentEvent),
    ) -> Result<StreamResult, TurnEnd> {
        let mut attempt = 0u32;
        let mut tried_basic = false;
        loop {
            if self.cancelled() {
                return Err(TurnEnd::Cancelled);
            }
            let err = match self.request_once(history, *profile, on_event) {
                Ok(reply) if !self.cancelled() => return Ok(reply),
                Ok(_) => return Err(TurnEnd::Cancelled),
                Err(err) => err.with_local(self.local).redact(self.key),
            };
            if self.cancelled() {
                return Err(TurnEnd::Cancelled);
            }
            let rejected_request = err.status == Some(400) && err.kind == ErrorKind::Other;
            if self.ep.kind == ProviderKind::Anthropic
                && *profile == Profile::Full
                && rejected_request
                && !tried_basic
            {
                tried_basic = true;
                *profile = Profile::Basic;
                on_event(AgentEvent::AttemptReset);
                continue;
            }
            if !err.is_retryable() || attempt >= self.retry.max_retries {
                return Err(TurnEnd::Failed(err));
            }
            let wait = retry_delay(&self.retry, attempt, err.retry_after);
            attempt += 1;
            on_event(AgentEvent::AttemptReset);
            on_event(AgentEvent::Retrying { wait, error: err });
            if !self.sleep(wait) {
                return Err(TurnEnd::Cancelled);
            }
        }
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    /// Waits in short slices so Detener is felt at once. `false` when cancelled.
    fn sleep(&self, wait: Duration) -> bool {
        let end = Instant::now() + wait;
        loop {
            if self.cancelled() {
                return false;
            }
            let now = Instant::now();
            if now >= end {
                return true;
            }
            thread::sleep((end - now).min(Duration::from_millis(100)));
        }
    }

    fn request_once(
        &self,
        history: &[Value],
        profile: Profile,
        on_event: &mut dyn FnMut(AgentEvent),
    ) -> Result<StreamResult, AgentError> {
        let ep = self.ep;
        let (url, headers, body, key_header) = match ep.kind {
            ProviderKind::Anthropic => {
                let (headers, body) =
                    anthropic::request(&ep.model, self.system, self.tools, history, profile);
                let key = (!self.key.trim().is_empty()).then(|| anthropic::key_header(self.key));
                (anthropic::messages_url(&ep.base_url), headers, body, key)
            }
            ProviderKind::OpenAi => {
                let (headers, body) = openai::request(&ep.model, self.system, self.tools, history);
                let key = openai::key_header(ep.key.as_deref());
                (openai::chat_url(&ep.base_url), headers, body, key)
            }
        };
        let mut req = self.agent.post(&url);
        for (name, value) in headers.into_iter().chain(key_header) {
            req = req.header(name, value);
        }
        let transport = |e: ureq::Error| transport_error(e, &ep.provider, self.local);
        let mut resp = req.send(body.to_string()).map_err(transport)?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let retry_after = resp
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(parse_retry_after);
            let text = resp.body_mut().read_to_string().unwrap_or_default();
            let err = match ep.kind {
                ProviderKind::Anthropic => anthropic::classify(status, &text, &ep.provider),
                ProviderKind::OpenAi => openai::classify(status, &text, &ep.provider),
            };
            return Err(err.with_retry_after(retry_after));
        }
        let events = SseReader::new(resp.body_mut().as_reader());
        let mut on_delta = |delta: StreamDelta| match delta {
            StreamDelta::Text(t) => on_event(AgentEvent::Text(t)),
            StreamDelta::Progress(p) => on_event(AgentEvent::Progress(p)),
        };
        match ep.kind {
            ProviderKind::Anthropic => anthropic::read_stream(events, &ep.provider, &mut on_delta),
            ProviderKind::OpenAi => openai::read_stream(events, &ep.provider, &mut on_delta),
        }
    }
}

/// `retry-after` in seconds (the date form is ignored).
fn parse_retry_after(value: &str) -> Option<Duration> {
    let secs: f64 = value.trim().parse().ok()?;
    (secs.is_finite() && secs >= 0.0).then(|| Duration::from_secs_f64(secs))
}
