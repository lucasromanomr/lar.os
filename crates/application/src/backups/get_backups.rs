use lar_domain::DomainError;
use lar_domain::backups::{BackupPlan, BackupRun};

use super::{BackupDeps, RestoreStatus};

/// A plan and its newest run.
#[derive(Debug, Clone)]
pub struct PlanOverview {
    pub plan: BackupPlan,
    pub last_run: Option<BackupRun>,
}

/// What the Backups page opens with.
#[derive(Debug, Clone)]
pub struct BackupsOverview {
    /// restic is installed.
    pub available: bool,
    pub busy: bool,
    pub plans: Vec<PlanOverview>,
    pub restore: Option<RestoreStatus>,
}

/// Use case: read the feature's state.
#[derive(Debug, Clone)]
pub struct GetBackups {
    deps: BackupDeps,
}

impl GetBackups {
    pub fn new(deps: BackupDeps) -> Self {
        Self { deps }
    }

    pub async fn execute(&self) -> Result<BackupsOverview, DomainError> {
        let mut plans = Vec::new();
        for plan in self.deps.plans.list().await? {
            let last_run = self.deps.runs.list(plan.id, 1).await?.into_iter().next();
            plans.push(PlanOverview { plan, last_run });
        }
        Ok(BackupsOverview {
            available: self.deps.engine.available().await,
            busy: self.deps.activity.is_busy(),
            plans,
            restore: self.deps.activity.restore(),
        })
    }
}
