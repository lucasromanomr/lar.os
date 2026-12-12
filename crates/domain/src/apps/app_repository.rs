use async_trait::async_trait;

use super::{AppDependency, AppId, DependencyGraph, InstalledApp};
use crate::DomainError;

/// Port: the record of apps the LarOS installed.
#[async_trait]
pub trait AppRepository: Send + Sync {
    /// All apps, by name.
    async fn list(&self) -> Result<Vec<InstalledApp>, DomainError>;
    async fn get(&self, id: &AppId) -> Result<Option<InstalledApp>, DomainError>;
    /// Inserts or replaces the record with the same id.
    async fn save(&self, app: &InstalledApp) -> Result<(), DomainError>;
    /// Removes the record; `false` when there was none.
    async fn delete(&self, id: &AppId) -> Result<bool, DomainError>;

    /// Snapshot of manually configured prerequisites.
    async fn dependencies(&self) -> Result<DependencyGraph, DomainError> {
        Ok(DependencyGraph::default())
    }
    /// Save and validate the whole graph in a single write transaction.
    async fn set_dependencies(&self, _owner: &AppId, _links: &[AppDependency]) -> Result<(), DomainError> {
        Err(DomainError::Unavailable("app dependencies"))
    }
}
