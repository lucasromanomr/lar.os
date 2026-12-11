use lar_domain::DomainError;
use lar_domain::backups::{PlanId, PlanSettings};

use super::BackupDeps;

/// Use case: change what a plan copies and keeps.
#[derive(Debug, Clone)]
pub struct UpdatePlan {
    deps: BackupDeps,
}

impl UpdatePlan {
    pub fn new(deps: BackupDeps) -> Self {
        Self { deps }
    }

    pub async fn execute(&self, id: PlanId, settings: PlanSettings) -> Result<(), DomainError> {
        let plan = self.deps.plan(id).await?;
        settings.check(&plan.folder)?;
        self.deps.plans.update(id, &settings).await
    }
}
