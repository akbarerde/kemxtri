//! Time source abstraction, injected into use cases instead of reading the
//! system clock directly.

use std::time::{SystemTime, UNIX_EPOCH};

/// Supplies the current time.
pub trait Clock: Send + Sync {
    /// Milliseconds since the Unix epoch.
    fn now_unix_ms(&self) -> i64;
}

/// The real wall clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

/// The largest millisecond magnitude a JavaScript `Date` (and
/// `Intl.DateTimeFormat`) accepts: ±8.64e15 ms (±100,000,000 days).
pub const MAX_JS_TIMESTAMP_MS: i64 = 8_640_000_000_000_000;

/// A stored Unix-ms timestamp as the f64 the frontend formats, clamped to
/// the JS Date range so landed out-of-range values cannot throw in render.
pub fn js_timestamp_ms(ms: i64) -> f64 {
    ms.clamp(-MAX_JS_TIMESTAMP_MS, MAX_JS_TIMESTAMP_MS) as f64
}

impl Clock for SystemClock {
    fn now_unix_ms(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
            .unwrap_or(0)
    }
}
