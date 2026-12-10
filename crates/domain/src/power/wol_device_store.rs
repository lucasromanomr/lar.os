use async_trait::async_trait;

use super::{NewWolDevice, WolDevice};
use crate::DomainError;

/// Port: saved Wake-on-LAN devices.
#[async_trait]
pub trait WolDeviceStore: Send + Sync {
    /// Every saved device, oldest first.
    async fn list(&self) -> Result<Vec<WolDevice>, DomainError>;
    /// Saves a device. `Conflict` when the MAC address is already saved.
    async fn add(&self, device: &NewWolDevice) -> Result<WolDevice, DomainError>;
    /// One device. `NotFound` when there is no device with that id.
    async fn get(&self, id: i64) -> Result<WolDevice, DomainError>;
    /// Forgets a device. `NotFound` when there is no device with that id.
    async fn remove(&self, id: i64) -> Result<(), DomainError>;
}
