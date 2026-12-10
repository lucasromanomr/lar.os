use async_trait::async_trait;

use super::{Settings, SettingsPatch};
use crate::DomainError;

/// Port: where the settings are kept.
#[async_trait]
pub trait SettingsStore: Send + Sync {
    /// Current settings; fields never saved read as their defaults.
    async fn load(&self) -> Result<Settings, DomainError>;
    /// Writes every field of `patch` in one atomic step and returns the
    /// settings as they are right after it. Fields not in the patch are left
    /// alone, so concurrent patches of different fields never undo each other.
    async fn save(&self, patch: &SettingsPatch) -> Result<Settings, DomainError>;
}
