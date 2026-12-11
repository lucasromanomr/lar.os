use lar_domain::DomainError;
use lar_domain::backups::{PlanId, Snapshot};

use super::BackupDeps;
use super::deps::repo_of;

/// Use case: the copies in a plan's repository, newest first.
#[derive(Debug, Clone)]
pub struct ListSnapshots {
    deps: BackupDeps,
}

impl ListSnapshots {
    pub fn new(deps: BackupDeps) -> Self {
        Self { deps }
    }

    pub async fn execute(&self, id: PlanId) -> Result<Vec<Snapshot>, DomainError> {
        let plan = self.deps.plan(id).await?;
        self.deps.engine.snapshots(&repo_of(&plan)).await
    }
}
