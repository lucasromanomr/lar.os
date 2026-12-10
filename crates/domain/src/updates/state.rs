//! What the updater is doing now.

use std::time::{Duration, SystemTime};

/// The updater's activity, as the screen shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    Downloading,
    /// The installer runs; LarOS restarts when it is done.
    Installing,
    /// The last check or install failed; its code says why.
    Failed,
}

impl UpdateState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Checking => "checking",
            Self::Downloading => "downloading",
            Self::Installing => "installing",
            Self::Failed => "failed",
        }
    }

    /// Downloading or installing: another install must wait.
    pub fn is_installing(self) -> bool {
        matches!(self, Self::Downloading | Self::Installing)
    }
}

/// How long the installer may run before LarOS should have restarted.
pub const INSTALL_TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// Whether an install started at `since` is overdue at `now`: LarOS did not
/// restart, so the installer failed and a new try is allowed. A clock set
/// back counts as not overdue.
pub fn install_timed_out(since: SystemTime, now: SystemTime) -> bool {
    now.duration_since(since).is_ok_and(|d| d >= INSTALL_TIMEOUT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_and_busy_states() {
        assert_eq!(UpdateState::default().as_str(), "idle");
        assert!(UpdateState::Downloading.is_installing());
        assert!(UpdateState::Installing.is_installing());
        assert!(!UpdateState::Checking.is_installing());
        assert!(!UpdateState::Failed.is_installing());
    }

    #[test]
    fn an_install_is_overdue_after_fifteen_minutes() {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        assert!(!install_timed_out(t, t + Duration::from_secs(14 * 60)));
        assert!(install_timed_out(t, t + INSTALL_TIMEOUT));
        assert!(!install_timed_out(t, t - Duration::from_secs(3600)));
    }
}
