//! The clock the original saw while rust-anything recorded it (`record --pin-clock`).
//!
//! While `record`, `diff`, `fuzz` and `gate` run, the clock is fixed at `RUST_ANYTHING_NOW_MS`;
//! without those variables (in production) the real clock is used.

use std::time::{SystemTime, UNIX_EPOCH};

fn real_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis() as i64)
}

/// Milliseconds since the Unix epoch, like JS `Date.now()`.
pub fn now_ms() -> i64 {
    std::env::var("RUST_ANYTHING_NOW_MS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(real_ms)
}
