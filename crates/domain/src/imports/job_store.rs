use std::time::SystemTime;

use async_trait::async_trait;

use super::{ImportJob, ImportJobId, ImportRequest};
use crate::DomainError;

/// Finished jobs kept in the history; older ones are deleted.
pub const KEPT_JOBS: usize = 100;

/// Port: the job history.
#[async_trait]
pub trait ImportJobStore: Send + Sync {
    /// Saves a new queued job and trims finished jobs past [`KEPT_JOBS`].
    async fn insert(&self, request: &ImportRequest, now: SystemTime) -> Result<ImportJob, DomainError>;
    /// Writes status, progress and times of an existing job.
    async fn save(&self, job: &ImportJob) -> Result<(), DomainError>;
    /// One job, if it exists.
    async fn get(&self, id: ImportJobId) -> Result<Option<ImportJob>, DomainError>;
    /// Newest first.
    async fn list(&self) -> Result<Vec<ImportJob>, DomainError>;
    /// At start-up: queued or running jobs of a previous run become failed.
    async fn fail_unfinished(&self, now: SystemTime) -> Result<u64, DomainError>;
}
