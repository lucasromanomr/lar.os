use async_trait::async_trait;

use super::DeliverySettings;
use crate::DomainError;

/// Port: where the delivery settings are kept, password included.
#[async_trait]
pub trait DeliverySettingsStore: Send + Sync {
    /// The saved settings, or the defaults.
    async fn load(&self) -> Result<DeliverySettings, DomainError>;
    /// Replaces the saved settings.
    async fn save(&self, settings: &DeliverySettings) -> Result<(), DomainError>;
}
