use async_trait::async_trait;

use super::EnergySettings;
use crate::DomainError;

/// Port: where the energy settings are kept.
#[async_trait]
pub trait EnergySettingsStore: Send + Sync {
    /// The saved settings, or the defaults when none were saved.
    async fn load(&self) -> Result<EnergySettings, DomainError>;
    /// Replaces the saved settings.
    async fn save(&self, settings: &EnergySettings) -> Result<(), DomainError>;
}
