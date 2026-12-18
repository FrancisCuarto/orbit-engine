//! How long to wait before trying a provider again.

use std::time::Duration;

/// The longest wait a provider's `retry-after` may ask for.
pub const MAX_RETRY_AFTER: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Retries after the first attempt.
    pub max_retries: u32,
    /// Wait before the first retry; it doubles on each retry.
    pub base: Duration,
    /// The doubling stops here.
    pub cap: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_retries: 4,
            base: Duration::from_secs(2),
            cap: Duration::from_secs(30),
        }
    }
}

/// Wait before retry number `attempt` (0 = the first retry). A provider's `retry-after` wins,
/// up to [`MAX_RETRY_AFTER`].
pub fn retry_delay(p: &RetryPolicy, attempt: u32, retry_after: Option<Duration>) -> Duration {
    if let Some(wait) = retry_after {
        return wait.min(MAX_RETRY_AFTER);
    }
    let factor = 2u32.checked_pow(attempt).unwrap_or(u32::MAX);
    p.base.checked_mul(factor).unwrap_or(p.cap).min(p.cap)
}
