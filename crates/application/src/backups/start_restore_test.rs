use lar_domain::DomainError;
use lar_domain::backups::{BackupPlan, PlanId};

use super::test_plan::test_plan;
use super::{Activity, BackupDeps};

/// Use case: test now that a plan's copies can be restored. It goes on in the
/// background; the result is kept on the plan.
#[derive(Debug, Clone)]
pub struct StartRestoreTest {
    deps: BackupDeps,
}

impl StartRestoreTest {
    pub fn new(deps: BackupDeps) -> Self {
        Self { deps }
    }

    /// `backup_already_running` while anything else runs; `backup_never_run`
    /// before the plan has made a copy.
    pub async fn execute(&self, id: PlanId) -> Result<(), DomainError> {
        let plan = self.deps.plan(id).await?;
        begin_test(&self.deps, plan).await
    }
}

/// Claims the feature and starts testing `plan` in the background.
pub(super) async fn begin_test(deps: &BackupDeps, plan: BackupPlan) -> Result<(), DomainError> {
    if !deps.engine.available().await {
        return Err(DomainError::Unavailable("restic"));
    }
    if deps.runs.list(plan.id, 1).await?.is_empty() {
        return Err(DomainError::conflict(
            "backup_never_run",
            "the plan has made no copies to test yet",
        ));
    }
    let busy = Activity::claim(&deps.activity)?;
    deps.activity.set_testing(Some(plan.id));
    let task_deps = deps.clone();
    deps.tasks.spawn(Box::pin(async move {
        let _busy = busy;
        test_plan(&task_deps, &plan).await;
        task_deps.activity.set_testing(None);
    }));
    Ok(())
}
