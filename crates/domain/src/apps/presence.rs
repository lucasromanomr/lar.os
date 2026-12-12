//! One word for what an app's icon should show, folded from the state of its
//! containers and the job working on it.

use super::{AppStatus, Job, JobKind, JobPhase};

/// What an app is doing, as its icon and badge show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppPresence {
    /// An install job runs; the app is not installed yet.
    Installing,
    /// An update or a rollback job runs.
    Updating,
    /// A settings or compose change is being applied.
    Reconfiguring,
    Removing,
    Running,
    /// Waiting for the newly installed interface.
    Preparing,
    /// Docker reports running but the app page did not respond as expected.
    Unavailable,
    Stopped,
    Restarting,
    Partial,
    /// The containers are gone, or the last job failed and the app is not fully running.
    Error,
    /// Docker could not be asked.
    Unknown,
}

impl AppPresence {
    /// The presence of a job while it runs.
    pub fn of_job(kind: JobKind) -> Self {
        match kind {
            JobKind::Install => Self::Installing,
            JobKind::Update | JobKind::Rollback => Self::Updating,
            JobKind::Reconfigure => Self::Reconfiguring,
            JobKind::Remove => Self::Removing,
        }
    }

    /// The specific phase takes precedence over a generic job badge.
    pub fn active(job: &Job) -> Self {
        if job.phase == JobPhase::Preparing {
            Self::Preparing
        } else {
            Self::of_job(job.kind)
        }
    }

    /// The presence of an installed app. A running job wins; without one,
    /// the containers' state, except that a failed last job reads as an
    /// error until the app runs again (a failed update that rolled back
    /// runs, so it reads `Running`).
    pub fn of(status: AppStatus, active: Option<&Job>, last_failed: bool) -> Self {
        if let Some(job) = active {
            return Self::active(job);
        }
        match status {
            AppStatus::Unknown => Self::Unknown,
            AppStatus::Missing => Self::Error,
            AppStatus::Running => Self::Running,
            _ if last_failed => Self::Error,
            AppStatus::Stopped => Self::Stopped,
            AppStatus::Restarting => Self::Restarting,
            AppStatus::Partial => Self::Partial,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{AppId, AppLabel, JobId};
    use super::*;

    fn job(kind: JobKind) -> Job {
        Job {
            id: JobId(1),
            app_id: AppId::parse("a").unwrap(),
            label: AppLabel::default(),
            kind,
            phase: JobPhase::Pulling,
            progress: 0.5,
            bytes_done: 0,
            bytes_total: 0,
            message: String::new(),
            error: None,
            error_code: None,
            error_params: vec![],
        }
    }

    #[test]
    fn a_running_job_wins() {
        use AppPresence as P;
        for (kind, expected) in [
            (JobKind::Install, P::Installing),
            (JobKind::Update, P::Updating),
            (JobKind::Rollback, P::Updating),
            (JobKind::Reconfigure, P::Reconfiguring),
            (JobKind::Remove, P::Removing),
        ] {
            let j = job(kind);
            assert_eq!(P::of(AppStatus::Running, Some(&j), true), expected, "{kind:?}");
            assert_eq!(P::of(AppStatus::Unknown, Some(&j), false), expected, "{kind:?}");
        }
    }

    #[test]
    fn without_a_job_the_containers_decide() {
        use AppPresence as P;
        use AppStatus as S;
        let table = [
            (S::Running, false, P::Running),
            (S::Running, true, P::Running),
            (S::Stopped, false, P::Stopped),
            (S::Stopped, true, P::Error),
            (S::Restarting, false, P::Restarting),
            (S::Restarting, true, P::Error),
            (S::Partial, false, P::Partial),
            (S::Partial, true, P::Error),
            (S::Missing, false, P::Error),
            (S::Unknown, true, P::Unknown),
        ];
        for (status, failed, expected) in table {
            assert_eq!(P::of(status, None, failed), expected, "{status:?} {failed}");
        }
    }
}
