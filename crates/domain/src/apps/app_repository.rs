use async_trait::async_trait;

use super::{AppId, InstalledApp};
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
}
