use lar_domain::DomainError;
use lar_domain::backups::PlanId;

use super::{Activity, BackupDeps};

/// Use case: forget a plan. Its copies stay in the folder, so a new plan on
/// the same folder (with the same password) finds them again.
#[derive(Debug, Clone)]
pub struct DeletePlan {
    deps: BackupDeps,
}

impl DeletePlan {
    pub fn new(deps: BackupDeps) -> Self {
        Self { deps }
    }

    pub async fn execute(&self, id: PlanId) -> Result<(), DomainError> {
        let _busy = Activity::claim(&self.deps.activity)?;
        if self.deps.plans.delete(id).await? {
            Ok(())
        } else {
            Err(DomainError::NotFound(format!("backup plan {}", id.0)))
        }
    }
}
