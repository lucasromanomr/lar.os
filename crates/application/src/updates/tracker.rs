//! What the updater is doing and what the last check found, shared by every
//! use case and the background task.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::updates::{LatestReleases, UpdateError, UpdateState};

/// A copy of the tracker at one moment.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Activity {
    pub state: UpdateState,
    /// Why the state is `Failed`.
    pub error_code: Option<&'static str>,
    /// RFC 3339 UTC for a check blocked by GitHub's rate limit.
    pub retry_at: Option<String>,
    pub latest: LatestReleases,
    pub last_checked: Option<SystemTime>,
}

/// The updater's state. A plain mutex: every section is a few assignments and
/// none spans an `.await`.
#[derive(Debug, Clone, Default)]
pub struct UpdateTracker(Arc<Mutex<Activity>>);

impl UpdateTracker {
    fn lock(&self) -> MutexGuard<'_, Activity> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The in-process activity. The detached installer has its own durable state.
    pub fn snapshot(&self) -> Activity {
        self.lock().clone()
    }

    /// Marks a check as running; refused while an install runs.
    pub(super) fn begin_check(&self) -> Result<(), DomainError> {
        let mut a = self.lock();
        if a.state.is_installing() {
            return Err(UpdateError::in_progress());
        }
        a.state = UpdateState::Checking;
        a.error_code = None;
        a.retry_at = None;
        Ok(())
    }

    /// Records a check's outcome. An install started meanwhile keeps its state.
    pub(super) fn finish_check(
        &self,
        found: Result<LatestReleases, (&'static str, Option<String>)>,
        now: SystemTime,
    ) {
        let mut a = self.lock();
        let (code, retry_at) = match found {
            Ok(latest) => {
                a.latest = latest;
                a.last_checked = Some(now);
                (None, None)
            }
            Err((code, retry_at)) => (Some(code), retry_at),
        };
        if a.state == UpdateState::Checking {
            a.state = if code.is_some() {
                UpdateState::Failed
            } else {
                UpdateState::Idle
            };
            a.error_code = code;
            a.retry_at = retry_at;
        }
    }

    /// Takes the one install slot: `update_in_progress` when it is taken.
    pub(super) fn begin_install(&self) -> Result<(), DomainError> {
        let mut a = self.lock();
        if a.state.is_installing() {
            return Err(UpdateError::in_progress());
        }
        a.state = UpdateState::Downloading;
        a.error_code = None;
        a.retry_at = None;
        Ok(())
    }

    /// Releases the in-process reservation after handoff or cancellation.
    pub(super) fn finish_install(&self) {
        let mut a = self.lock();
        if a.state == UpdateState::Downloading {
            a.state = UpdateState::Idle;
        }
    }

    /// The install failed with `code`; the slot is free again.
    pub(super) fn fail(&self, code: &'static str) {
        let mut a = self.lock();
        a.state = UpdateState::Failed;
        a.error_code = Some(code);
        a.retry_at = None;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn t(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + secs)
    }

    #[test]
    fn one_install_at_a_time_and_no_check_during_it() {
        let tracker = UpdateTracker::default();
        tracker.begin_install().unwrap();
        assert_eq!(
            tracker.begin_install().unwrap_err().code(),
            Some("update_in_progress")
        );
        assert_eq!(
            tracker.begin_check().unwrap_err().code(),
            Some("update_in_progress")
        );
        tracker.fail("update_checksum_mismatch");
        let a = tracker.snapshot();
        assert_eq!(
            (a.state, a.error_code),
            (UpdateState::Failed, Some("update_checksum_mismatch"))
        );
        tracker.begin_install().unwrap();
    }

    #[test]
    fn finishing_handoff_releases_the_local_reservation() {
        let tracker = UpdateTracker::default();
        tracker.begin_install().unwrap();
        tracker.finish_install();
        assert_eq!(tracker.snapshot().state, UpdateState::Idle);
        tracker.begin_install().unwrap();
    }

    #[test]
    fn a_check_keeps_the_last_result_when_it_fails() {
        let tracker = UpdateTracker::default();
        tracker.begin_check().unwrap();
        tracker.finish_check(Ok(LatestReleases::default()), t(5));
        assert_eq!(tracker.snapshot().last_checked, Some(t(5)));
        tracker.begin_check().unwrap();
        tracker.finish_check(Err(("update_check_failed", None)), t(7));
        let a = tracker.snapshot();
        assert_eq!(a.last_checked, Some(t(5)));
        assert_eq!(
            (a.state, a.error_code),
            (UpdateState::Failed, Some("update_check_failed"))
        );
    }

    #[test]
    fn a_check_ending_during_an_install_leaves_the_install_alone() {
        let tracker = UpdateTracker::default();
        tracker.begin_check().unwrap();
        tracker.begin_install().unwrap();
        tracker.finish_check(Err(("update_check_failed", None)), t(2));
        assert_eq!(tracker.snapshot().state, UpdateState::Downloading);
    }
}
