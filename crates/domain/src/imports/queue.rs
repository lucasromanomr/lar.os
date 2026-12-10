use super::ImportJobId;
use crate::DomainError;

/// Port: hands a saved job to the single background worker.
pub trait ImportQueue: Send + Sync {
    /// `Conflict` when too many jobs already wait.
    fn enqueue(&self, id: ImportJobId) -> Result<(), DomainError>;
}
