use futures_util::stream;
use lar_domain::DomainError;
use lar_domain::imports::{ImportJobId, JobStream};

use super::ImportDeps;

/// Use case: follow a job's progress until it finishes.
#[derive(Debug, Clone)]
pub struct WatchImport {
    deps: ImportDeps,
}

impl WatchImport {
    /// Wires the use case to its ports.
    pub fn new(deps: ImportDeps) -> Self {
        Self { deps }
    }

    /// Live snapshots for a tracked job; a single stored snapshot for a
    /// finished one; `NotFound` for an unknown id.
    pub async fn execute(&self, id: ImportJobId) -> Result<JobStream, DomainError> {
        if let Some(live) = self.deps.hub.watch(id) {
            return Ok(live);
        }
        let job = self
            .deps
            .store
            .get(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("import".into()))?;
        Ok(Box::pin(stream::once(async move { job })))
    }
}
