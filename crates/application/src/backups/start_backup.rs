use lar_domain::DomainError;
use lar_domain::backups::{BackupPlan, BackupRun, PlanId};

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
        begin_backup(&self.deps, plan).await
    }
}

/// Claims the feature and starts a run of `plan` in the background.
pub(super) async fn begin_backup(deps: &BackupDeps, plan: BackupPlan) -> Result<BackupRun, DomainError> {
    if !deps.engine.available().await {
        return Err(DomainError::Unavailable("restic"));
    }
    let busy = Activity::claim(&deps.activity)?;
    let run = deps.runs.start(plan.id, deps.clock.now()).await?;
    let task_deps = deps.clone();
    let started = run.clone();
    deps.tasks.spawn(Box::pin(async move {
        let _busy = busy;
        copy_plan(&task_deps, &plan, run).await;
    }));
    Ok(started)
}
