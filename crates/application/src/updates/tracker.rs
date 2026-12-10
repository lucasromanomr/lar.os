//! What the updater is doing and what the last check found, shared by every
//! use case and the background task.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::updates::{LatestReleases, UpdateError, UpdateState, install_timed_out};

/// A copy of the tracker at one moment.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Activity {
    pub state: UpdateState,
    /// 0..1 while downloading.
    pub progress: Option<f64>,
    /// Why the state is `Failed`.
    pub error_code: Option<&'static str>,
    pub latest: LatestReleases,
    pub last_checked: Option<SystemTime>,
    installing_since: Option<SystemTime>,
}

/// The updater's state. A plain mutex: every section is a few assignments and
/// none spans an `.await`.
#[derive(Debug, Clone, Default)]
pub struct UpdateTracker(Arc<Mutex<Activity>>);

impl UpdateTracker {
    fn lock(&self) -> MutexGuard<'_, Activity> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The activity at `now`. An install that ran past its timeout reads as failed.
    pub fn snapshot(&self, now: SystemTime) -> Activity {
        let mut a = self.lock();
        expire(&mut a, now);
        a.clone()
    }

    /// Marks a check as running; refused while an install runs.
    pub(super) fn begin_check(&self, now: SystemTime) -> Result<(), DomainError> {
        let mut a = self.lock();
        expire(&mut a, now);
        if a.state.is_installing() {
            return Err(UpdateError::in_progress());
        }
        a.state = UpdateState::Checking;
        a.error_code = None;
        Ok(())
    }

    /// Records a check's outcome. An install started meanwhile keeps its state.
    pub(super) fn finish_check(&self, found: Result<LatestReleases, &'static str>, now: SystemTime) {
        let mut a = self.lock();
        let failed = found.as_ref().err().copied();
        if let Ok(latest) = found {
            a.latest = latest;
            a.last_checked = Some(now);
        }
        if a.state == UpdateState::Checking {
            a.state = if failed.is_some() {
                UpdateState::Failed
            } else {
                UpdateState::Idle
            };
            a.error_code = failed;
        }
    }

    /// Takes the one install slot: `update_in_progress` when it is taken.
    pub(super) fn begin_install(&self, now: SystemTime) -> Result<(), DomainError> {
        let mut a = self.lock();
        expire(&mut a, now);
        if a.state.is_installing() {
            return Err(UpdateError::in_progress());
        }
        a.state = UpdateState::Downloading;
        a.progress = Some(0.0);
        a.error_code = None;
        Ok(())
    }

    pub(super) fn set_progress(&self, share: f64) {
        let mut a = self.lock();
        if a.state == UpdateState::Downloading {
            a.progress = Some(share.clamp(0.0, 1.0));
        }
    }

    /// The installer was handed the package.
    pub(super) fn installing(&self, now: SystemTime) {
        let mut a = self.lock();
        a.state = UpdateState::Installing;
        a.progress = None;
        a.installing_since = Some(now);
    }

    /// The install failed with `code`; the slot is free again.
    pub(super) fn fail(&self, code: &'static str) {
        let mut a = self.lock();
        a.state = UpdateState::Failed;
        a.progress = None;
        a.error_code = Some(code);
        a.installing_since = None;
    }
}

fn expire(a: &mut Activity, now: SystemTime) {
    if a.state == UpdateState::Installing
        && a.installing_since
            .is_some_and(|since| install_timed_out(since, now))
    {
        a.state = UpdateState::Failed;
        a.error_code = Some("update_install_failed");
        a.installing_since = None;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lar_domain::updates::INSTALL_TIMEOUT;

    use super::*;

    fn t(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + secs)
    }

    #[test]
    fn one_install_at_a_time_and_no_check_during_it() {
        let tracker = UpdateTracker::default();
        tracker.begin_install(t(0)).unwrap();
        assert_eq!(
            tracker.begin_install(t(1)).unwrap_err().code(),
            Some("update_in_progress")
        );
        assert_eq!(
            tracker.begin_check(t(1)).unwrap_err().code(),
            Some("update_in_progress")
        );
        tracker.fail("update_checksum_mismatch");
        let a = tracker.snapshot(t(2));
        assert_eq!(
            (a.state, a.error_code),
            (UpdateState::Failed, Some("update_checksum_mismatch"))
        );
        tracker.begin_install(t(3)).unwrap();
    }

    #[test]
    fn progress_counts_only_while_downloading() {
        let tracker = UpdateTracker::default();
        tracker.set_progress(0.5);
        assert_eq!(tracker.snapshot(t(0)).progress, None);
        tracker.begin_install(t(0)).unwrap();
        tracker.set_progress(1.7);
        assert_eq!(tracker.snapshot(t(0)).progress, Some(1.0));
        tracker.installing(t(1));
        assert_eq!(tracker.snapshot(t(1)).progress, None);
    }

    #[test]
    fn an_install_that_never_restarts_lar_times_out() {
        let tracker = UpdateTracker::default();
        tracker.begin_install(t(0)).unwrap();
        tracker.installing(t(0));
        assert_eq!(tracker.snapshot(t(60)).state, UpdateState::Installing);
        let later = t(0) + INSTALL_TIMEOUT;
        let a = tracker.snapshot(later);
        assert_eq!(
            (a.state, a.error_code),
            (UpdateState::Failed, Some("update_install_failed"))
        );
        tracker.begin_install(later).unwrap();
    }

    #[test]
    fn a_check_keeps_the_last_result_when_it_fails() {
        let tracker = UpdateTracker::default();
        tracker.begin_check(t(0)).unwrap();
        tracker.finish_check(Ok(LatestReleases::default()), t(5));
        assert_eq!(tracker.snapshot(t(5)).last_checked, Some(t(5)));
        tracker.begin_check(t(6)).unwrap();
        tracker.finish_check(Err("update_check_failed"), t(7));
        let a = tracker.snapshot(t(7));
        assert_eq!(a.last_checked, Some(t(5)));
        assert_eq!(
            (a.state, a.error_code),
            (UpdateState::Failed, Some("update_check_failed"))
        );
    }

    #[test]
    fn a_check_ending_during_an_install_leaves_the_install_alone() {
        let tracker = UpdateTracker::default();
        tracker.begin_check(t(0)).unwrap();
        tracker.begin_install(t(1)).unwrap();
        tracker.finish_check(Err("update_check_failed"), t(2));
        assert_eq!(tracker.snapshot(t(2)).state, UpdateState::Downloading);
    }
}
