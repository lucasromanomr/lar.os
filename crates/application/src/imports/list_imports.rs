use lar_domain::DomainError;
use lar_domain::imports::ImportJob;

use super::ImportDeps;

/// Use case: the job history with live progress for jobs still running.
#[derive(Debug, Clone)]
pub struct ListImports {
    deps: ImportDeps,
}

impl ListImports {
    /// Wires the use case to its ports.
    pub fn new(deps: ImportDeps) -> Self {
        Self { deps }
    }

    /// Newest first; a tracked job shows its latest snapshot.
    pub async fn execute(&self) -> Result<Vec<ImportJob>, DomainError> {
        let jobs = self.deps.store.list().await?;
        Ok(jobs
            .into_iter()
            .map(|job| self.deps.hub.latest(job.id).unwrap_or(job))
            .collect())
    }
}
