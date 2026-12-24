//! The Orbit Engine assistant without a UI: provider formats, streaming, retries and errors.
//!
//! Nothing here touches the GPU or egui. Studio drives it from a background thread.

mod agent;
pub mod anthropic;
mod error;
mod http;
pub mod openai;
mod program;
mod retry;
mod sse;
#[cfg(feature = "test-support")]
pub mod testing;

use serde_json::Value;

pub use agent::{
    run_turn, AgentEvent, Endpoint, ProviderKind, ToolHost, Turn, TurnEnd, CANCELLED_TEXT,
    MAX_TOOL_CALLS, STEP_LIMIT_TEXT,
};
pub use error::{AgentError, ErrorKind, Lang};
pub use http::{check_url, http_agent, is_local_url, transport_error};
pub use program::{
    check_at, check_program, find_program, run_program_turn, sign_in, sign_in_at,
    stop_all_programs, Program, ProgramState, ProgramTurn,
};
pub use retry::{retry_delay, RetryPolicy, MAX_RETRY_AFTER};
pub use sse::{SseEvent, SseReader};

/// How much of a provider's newest request features to use. `Basic` is the fallback when a
/// provider or model rejects the full request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Full,
    Basic,
}

/// Something to show while a reply streams in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamDelta {
    /// Words of the answer.
    Text(String),
    /// A note on what the AI is doing (its progress updates or reasoning summary).
    Progress(String),
}

/// A tool the model asked to run. `input` is `Err(raw text)` when the model's arguments were
/// not a JSON object; the tool then answers with an error the model can read.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub input: Result<Value, String>,
}

/// One complete streamed reply.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamResult {
    /// The assistant message to append to the history, exactly as the provider needs it back.
    pub message: Value,
    pub stop_reason: String,
    pub tool_calls: Vec<ToolCall>,
}

/// What a tool produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutcome {
    pub text: String,
    pub image_png: Option<Vec<u8>>,
    pub is_error: bool,
}

/// Text cut to at most `max` characters, for error details.
pub(crate) fn clip(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_string(),
    }
}
