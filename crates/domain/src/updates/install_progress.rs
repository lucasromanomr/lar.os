//! Progress shared by the server and the detached installer.

use std::time::SystemTime;

use async_trait::async_trait;

use super::{Version, install_timed_out};
use crate::DomainError;

/// Current action in the persisted install.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InstallStep {
    /// Download the release archive.
    Download,
    /// Compare the release checksum.
    Verify,
    /// Unpack the verified archive.
    Prepare,
    /// Hand off to systemd.
    Launch,
    /// Stop the old service.
    Stop,
    /// Replace the program and web files.
    Replace,
    /// Start the new service.
    Restart,
    /// Wait for the new service to answer.
    Health,
    /// Restore the previous release.
    Rollback,
}

impl InstallStep {
    /// Stable action names shared with the shell installer.
    pub const ALL: [Self; 9] = [
        Self::Download,
        Self::Verify,
        Self::Prepare,
        Self::Launch,
        Self::Stop,
        Self::Replace,
        Self::Restart,
        Self::Health,
        Self::Rollback,
    ];

    /// Name used in the persisted snapshot.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Download => "download",
            Self::Verify => "verify",
            Self::Prepare => "prepare",
            Self::Launch => "launch",
            Self::Stop => "stop",
            Self::Replace => "replace",
            Self::Restart => "restart",
            Self::Health => "health",
            Self::Rollback => "rollback",
        }
    }
}

/// Result of the current or most recent install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallOutcome {
    /// Work is still running.
    Running,
    /// The new release answered its health check.
    Succeeded,
    /// The previous release was restored and answered its health check.
    RolledBack,
    /// Installation or recovery failed.
    Failed,
}

impl InstallOutcome {
    /// Stable result names shared with the shell installer.
    pub const ALL: [Self; 4] = [Self::Running, Self::Succeeded, Self::RolledBack, Self::Failed];

    /// Name used in the persisted snapshot.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::RolledBack => "rolled_back",
            Self::Failed => "failed",
        }
    }
}

/// One install's durable snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallProgress {
    /// Start time, also used to associate log lines with this attempt.
    pub started_at: SystemTime,
    /// Most recent change to the snapshot.
    pub updated_at: SystemTime,
    /// Version running before the update, when available to a manual installer.
    pub from: Option<Version>,
    /// Release being installed, when available to a manual installer.
    pub to: Option<Version>,
    /// Current or last action.
    pub step: InstallStep,
    /// Whole percent of the archive downloaded.
    pub download_percent: u8,
    /// The action that made the installer start recovery.
    pub rollback_from: Option<InstallStep>,
    /// Final result or running.
    pub outcome: InstallOutcome,
    /// When the result was recorded.
    pub finished_at: Option<SystemTime>,
}

impl InstallProgress {
    /// Whether this attempt installed `version` and it did not work: it was undone, or it failed
    /// once the installer had it. A broken download says nothing about the release.
    pub fn did_not_work(&self, version: &Version) -> bool {
        self.to.as_ref() == Some(version)
            && match self.outcome {
                InstallOutcome::RolledBack => true,
                InstallOutcome::Failed => self.step > InstallStep::Launch,
                InstallOutcome::Running | InstallOutcome::Succeeded => false,
            }
    }

    /// Returns an expired attempt as failed. Before handoff only the original
    /// server can still be working. After handoff systemd survives the restart.
    pub fn reconcile(&mut self, preparing: bool, now: SystemTime) {
        if self.outcome != InstallOutcome::Running {
            return;
        }
        if self.step < InstallStep::Launch {
            if preparing {
                return;
            }
            self.finished_at = Some(self.updated_at);
        } else if install_timed_out(self.updated_at, now) {
            self.finished_at = Some(self.updated_at + super::INSTALL_TIMEOUT);
        } else {
            return;
        }
        self.outcome = InstallOutcome::Failed;
    }
}

/// A timestamped action from the current attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallLogLine {
    /// Position in the log, stable when the oldest lines drop off.
    pub seq: u64,
    /// UTC time of recording.
    pub at: SystemTime,
    /// Severity of the message.
    pub error: bool,
    /// Installer action, in English.
    pub text: String,
}

/// Stores progress where both the server and the detached installer can see it.
#[async_trait]
pub trait InstallJournal: Send + Sync {
    /// Reads the last recorded state.
    async fn read(&self) -> Result<Option<InstallProgress>, DomainError>;
    /// Appends an action and atomically replaces the state.
    async fn record(&self, state: &InstallProgress, message: &str) -> Result<(), DomainError>;
    /// Reads up to 200 recent lines for the given attempt.
    async fn lines(&self, started_at: SystemTime) -> Result<Vec<InstallLogLine>, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preparation_needs_its_original_server_and_handoff_can_outlive_it() {
        let now = SystemTime::UNIX_EPOCH;
        let mut install = InstallProgress {
            started_at: now,
            updated_at: now,
            from: None,
            to: None,
            step: InstallStep::Verify,
            download_percent: 100,
            rollback_from: None,
            outcome: InstallOutcome::Running,
            finished_at: None,
        };
        install.reconcile(true, now);
        assert_eq!(install.outcome, InstallOutcome::Running);

        let mut handed_off = install.clone();
        install.reconcile(false, now);
        assert_eq!(install.outcome, InstallOutcome::Failed);

        handed_off.step = InstallStep::Health;
        handed_off.reconcile(false, now);
        assert_eq!(handed_off.outcome, InstallOutcome::Running);
        handed_off.reconcile(false, now + super::super::INSTALL_TIMEOUT);
        assert_eq!(handed_off.outcome, InstallOutcome::Failed);
    }
}
