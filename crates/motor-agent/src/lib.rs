//! The AIFENGINE assistant without a UI: provider formats, streaming, retries and errors.
//!
//! Nothing here touches the GPU or egui. Studio drives it from a background thread.

mod error;
mod http;
mod retry;
mod sse;
#[cfg(feature = "test-support")]
pub mod testing;

pub use error::{AgentError, ErrorKind};
pub use http::{check_url, http_agent, is_local_url, transport_error};
pub use retry::{retry_delay, RetryPolicy, MAX_RETRY_AFTER};
pub use sse::{SseEvent, SseReader};
