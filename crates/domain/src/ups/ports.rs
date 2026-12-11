use async_trait::async_trait;

use crate::DomainError;

use super::{UpsDevice, UpsSettings};

/// Port: reads the UPS through NUT.
#[async_trait]
pub trait UpsMonitor: Send + Sync {
    /// The first UPS NUT knows, `None` when it knows none. Fails with `ups_nut_missing` when NUT
    /// is not installed.
    async fn read(&self) -> Result<Option<UpsDevice>, DomainError>;
}

/// Port: installs NUT and sets it up for a UPS plugged in over USB.
#[async_trait]
pub trait UpsSetup: Send + Sync {
    /// The name given to the UPS found. Fails with `ups_not_found` when no USB UPS answers.
    async fn configure(&self) -> Result<String, DomainError>;
}

/// Port: the UPS settings.
#[async_trait]
pub trait UpsSettingsStore: Send + Sync {
    async fn get(&self) -> Result<UpsSettings, DomainError>;
    async fn save(&self, settings: UpsSettings) -> Result<(), DomainError>;
}
