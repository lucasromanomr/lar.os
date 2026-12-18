//! A one-off isolated application check, independent of scheduled integrity checks.

use lar_domain::DomainError;
use lar_domain::backups::{MemosCopy, PlanId, SnapshotId, TrialFailure};
use lar_domain::notifications::{Category, Level, NewNotification};

use super::deps::repo_of;
use super::{Activity, BackupDeps};

/// Rehearses an app's startup without ever touching its installed instance.
#[derive(Debug, Clone)]
pub struct TestBackupApp {
    deps: BackupDeps,
}

impl TestBackupApp {
    /// Uses the plan's own repository and shares the existing backup lock.
    pub fn new(deps: BackupDeps) -> Self {
        Self { deps }
    }

    /// Accepts only an exact snapshot from this repository and a trusted recipe.
    pub async fn execute(&self, id: PlanId, snapshot: SnapshotId) -> Result<(), DomainError> {
        let _busy = Activity::claim(&self.deps.activity)?;
        let plan = self.deps.plan(id).await?;
        let repo = repo_of(&plan);
        let selected = self
            .deps
            .engine
            .snapshots(&repo)
            .await?
            .into_iter()
            .find(|s| s.id == snapshot)
            .ok_or_else(|| DomainError::NotFound(format!("snapshot {snapshot}")))?;
        let copy = MemosCopy::from_snapshot(&selected)?;
        let result = self.deps.engine.test_memos(&repo, &copy).await;
        let (level, event) = match result {
            Ok(()) => (Level::Info, "backup_trial_passed"),
            Err(TrialFailure::Capacity) => (Level::Info, "backup_trial_capacity"),
            Err(TrialFailure::Isolation) => (Level::Info, "backup_trial_isolation"),
            Err(TrialFailure::Image) => (Level::Info, "backup_trial_image"),
            Err(_) => (Level::Warning, "backup_trial_failed"),
        };
        let short = &snapshot.as_str()[..8];
        let notice = NewNotification::new(
            Category::Backup,
            level,
            event,
            format!("Memos startup check of copy {short}: {event}"),
        )
        .with("plan", &plan.settings.name)
        .with("copy", short);
        self.deps.notifier.notify(notice).await;
        result.map_err(TrialFailure::error)
    }
}
