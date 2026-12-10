use std::time::Duration;

/// A mount process that stayed up this long counts as healthy again: the
/// next crash starts the back-off from the beginning.
pub const STABLE_RUN: Duration = Duration::from_secs(60);
/// Longest wait between two restarts.
const MAX_DELAY: Duration = Duration::from_secs(300);

/// Wait before restart number `attempt` (1-based) of a crashed mount
/// process: 1 s, 2 s, 4 s ... doubling up to 5 minutes, so a drive whose
/// token was revoked does not spin, and one that lost the network comes back
/// on its own.
pub fn restart_delay(attempt: u32) -> Duration {
    let secs = 1u64.checked_shl(attempt.saturating_sub(1)).unwrap_or(u64::MAX);
    Duration::from_secs(secs).min(MAX_DELAY)
}

/// What the supervised `rclone mount` process of a drive is doing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ProcessState {
    /// No process (never started, or stopped on purpose).
    #[default]
    Stopped,
    /// Started; not known to be mounted yet.
    Starting,
    /// Up and running.
    Running,
    /// It ended unexpectedly; restart number `attempt` comes after a back-off.
    Restarting { attempt: u32, last_error: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doubles_up_to_five_minutes() {
        let delays: Vec<u64> = (1..=11).map(|a| restart_delay(a).as_secs()).collect();
        assert_eq!(delays, [1, 2, 4, 8, 16, 32, 64, 128, 256, 300, 300]);
        assert_eq!(restart_delay(0), Duration::from_secs(1));
        assert_eq!(restart_delay(u32::MAX), MAX_DELAY);
    }
}
