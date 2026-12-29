//! Login and password verification share an in-memory sliding window.
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(300);
const MAX_FAILURES: usize = 5;

/// Check before deriving a key. The fifth rejection is still a credential
/// error. Blocked requests never add timestamps or extend the deadline.
pub fn retry_after_ms(failures: &mut Vec<Instant>, now: Instant) -> u64 {
    failures.retain(|&at| now.saturating_duration_since(at) < WINDOW);
    if failures.len() < MAX_FAILURES {
        return 0;
    }
    let remaining = WINDOW - now.saturating_duration_since(failures[0]);
    remaining.as_nanos().div_ceil(1_000_000) as u64
}
