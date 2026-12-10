use async_trait::async_trait;

use crate::DomainError;

/// Port: the old system's Docker Compose projects, set aside while LarOS takes an
/// app over and put back if that fails.
#[async_trait]
pub trait LegacyStacks: Send + Sync {
    /// Stops the project's containers and renames them aside, so the new project
    /// can use their names and ports. Nothing is deleted. Returns how many were parked.
    /// A failure can leave the project partly parked; `restore` undoes that too.
    async fn park(&self, project: &str) -> Result<usize, DomainError>;
    /// Undoes `park`, also a partial one: original names and restart policies back,
    /// and the containers start again. Safe to retry after a failure.
    async fn restore(&self, project: &str) -> Result<(), DomainError>;
}
