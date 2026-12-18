use lar_domain::DomainError;
use lar_domain::backups::{BackupRepo, PlanId, Snapshot};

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
        self.recover(&repo_of(&plan)).await
    }

    /// Reads an existing repository without creating a plan or initializing the folder.
    pub async fn recover(&self, repo: &BackupRepo) -> Result<Vec<Snapshot>, DomainError> {
        self.deps.engine.snapshots(repo).await
    }
}
