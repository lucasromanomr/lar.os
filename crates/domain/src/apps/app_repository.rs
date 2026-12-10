use async_trait::async_trait;

use super::{AppId, AppRecord, InstallStatus};
use crate::DomainError;

/// Port: what Lar remembers about the apps it installed.
#[async_trait]
pub trait AppRepository: Send + Sync {
    async fn list(&self) -> Result<Vec<AppRecord>, DomainError>;
    async fn get(&self, id: &AppId) -> Result<Option<AppRecord>, DomainError>;
    /// Saves a new install. Fails with `Conflict` when the app is already
    /// there, unless its last install failed (then it is replaced).
    async fn claim(&self, record: &AppRecord) -> Result<(), DomainError>;
    async fn set_status(&self, id: &AppId, status: &InstallStatus) -> Result<(), DomainError>;
    async fn delete(&self, id: &AppId) -> Result<(), DomainError>;
    /// Marks installs and updates cut short by a restart as failed.
    async fn fail_unfinished(&self) -> Result<(), DomainError>;
}
