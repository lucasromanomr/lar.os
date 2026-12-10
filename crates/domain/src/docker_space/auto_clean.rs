use std::time::{Duration, SystemTime};

use async_trait::async_trait;

use crate::DomainError;

/// Time between two weekly cleanups.
pub const AUTO_CLEAN_EVERY: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// The weekly cleanup of unused images: off unless the owner turns it on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AutoClean {
    pub enabled: bool,
    pub last_run: Option<SystemTime>,
}

impl AutoClean {
    /// Whether a cleanup is due at `now`: switched on, and a week since the
    /// last one (or never run). A clock set back counts as not due.
    pub fn is_due(&self, now: SystemTime) -> bool {
        self.enabled
            && self
                .last_run
                .is_none_or(|last| now.duration_since(last).is_ok_and(|d| d >= AUTO_CLEAN_EVERY))
    }
}

/// Port: where the weekly cleanup's switch and last run are kept.
#[async_trait]
pub trait AutoCleanStore: Send + Sync {
    /// The saved state; off and never run when nothing was saved.
    async fn get(&self) -> Result<AutoClean, DomainError>;
    async fn set_enabled(&self, enabled: bool) -> Result<(), DomainError>;
    async fn record_run(&self, at: SystemTime) -> Result<(), DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: Duration = Duration::from_secs(86_400);

    #[test]
    fn due_a_week_after_the_last_run() {
        let now = SystemTime::UNIX_EPOCH + 100 * DAY;
        let on = |last: Option<SystemTime>| AutoClean {
            enabled: true,
            last_run: last,
        };
        assert!(on(None).is_due(now));
        assert!(on(Some(now - 7 * DAY)).is_due(now));
        assert!(!on(Some(now - 6 * DAY)).is_due(now));
        assert!(!on(Some(now + DAY)).is_due(now));
        assert!(!AutoClean::default().is_due(now));
    }
}
