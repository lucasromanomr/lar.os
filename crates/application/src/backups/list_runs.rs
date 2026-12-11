use lar_domain::DomainError;
use lar_domain::backups::{BackupRun, PlanId};

use super::BackupDeps;

/// How many runs of a plan are listed.
pub const RUNS_SHOWN: u32 = 50;

/// Use case: a plan's last runs, newest first.
#[derive(Debug, Clone)]
pub struct ListRuns {
    deps: BackupDeps,
}

impl ListRuns {
    pub fn new(deps: BackupDeps) -> Self {
        Self { deps }
    }

    pub async fn execute(&self, id: PlanId) -> Result<Vec<BackupRun>, DomainError> {
        self.deps.plan(id).await?;
        self.deps.runs.list(id, RUNS_SHOWN).await
    }
}
