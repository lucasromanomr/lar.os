use std::time::Duration;

use async_trait::async_trait;

use super::{NetworkSnapshot, PrimaryLink, Ssid, WifiNetwork, WifiPassword};
use crate::DomainError;

/// Longest one change (`connect_wifi`, `disconnect_wifi`, `forget_wifi`,
/// `set_wifi_enabled`, `apply_primary`) may run. An implementation gives up once
/// it passes and sends nothing more, so no change lands after its restore point
/// has been rolled back.
pub const CHANGE_LIMIT: Duration = Duration::from_secs(45);

/// Port: reads and changes the machine's network through its network manager.
/// `Unavailable` when there is no network manager or no Wi-Fi device.
#[async_trait]
pub trait NetworkControl: Send + Sync {
    async fn snapshot(&self) -> Result<NetworkSnapshot, DomainError>;
    /// Asks the Wi-Fi device to scan; results show up in `wifi_networks` later.
    async fn request_scan(&self) -> Result<(), DomainError>;
    /// Every access point seen, one entry per access point (not deduplicated).
    async fn wifi_networks(&self) -> Result<Vec<WifiNetwork>, DomainError>;
    /// Activates a saved profile for `ssid`, or creates one. `password` is `None` for open networks.
    async fn connect_wifi(
        &self,
        ssid: &Ssid,
        password: Option<&WifiPassword>,
        hidden: bool,
    ) -> Result<(), DomainError>;
    async fn disconnect_wifi(&self) -> Result<(), DomainError>;
    /// Deletes every saved profile for `ssid`; `NotFound` if there is none.
    async fn forget_wifi(&self, ssid: &Ssid) -> Result<(), DomainError>;
    async fn set_wifi_enabled(&self, enabled: bool) -> Result<(), DomainError>;
    /// Sets route metrics of the active connections, at run time only, so `link` wins.
    /// Touches only connections whose metric differs from the wanted one.
    async fn apply_primary(&self, link: &PrimaryLink) -> Result<(), DomainError>;
}
