//! Removing an app's local routes and their remote publications.

use async_trait::async_trait;

use super::AppId;
use crate::DomainError;
use crate::gateway::Hostname;

/// Cleans up public names when a Remove job has stopped the app.
#[async_trait]
pub trait AppPublicNames: Send + Sync {
    /// Removes local routes, then returns the names whose remote cleanup needs a retry.
    /// A local cleanup error fails the job before the installed app record is deleted.
    async fn remove(&self, app: &AppId) -> Result<Vec<Hostname>, DomainError>;
}
