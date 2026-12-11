use lar_domain::DomainError;
use lar_domain::backups::{BackupRun, PlanId};

use super::copy_items::copy_plan;
use super::{Activity, BackupDeps};

/// Use case: start a run of a plan now. It goes on in the background; the
/// run is saved after each item so its progress can be read.
#[derive(Debug, Clone)]
pub struct StartBackup {
    deps: BackupDeps,
}

impl StartBackup {
    pub fn new(deps: BackupDeps) -> Self {
        Self { deps }
    }

    /// The run as it starts, or `backup_already_running`.
    pub async fn execute(&self, id: PlanId) -> Result<BackupRun, DomainError> {
        let plan = self.deps.plan(id).await?;
        if !self.deps.engine.available().await {
            return Err(DomainError::Unavailable("restic"));
        }
        let busy = Activity::claim(&self.deps.activity)?;
        let run = self.deps.runs.start(plan.id, self.deps.clock.now()).await?;
        let deps = self.deps.clone();
        let started = run.clone();
        self.deps.tasks.spawn(Box::pin(async move {
            let _busy = busy;
            copy_plan(&deps, &plan, run).await;
        }));
        Ok(started)
    }
}
