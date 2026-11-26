use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds since the Unix epoch, as live activities count time.
pub fn millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}
