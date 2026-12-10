use async_trait::async_trait;

use super::MacAddress;
use crate::DomainError;

/// Port: the local network, as far as Wake-on-LAN needs it.
#[async_trait]
pub trait WakeSender: Send + Sync {
    /// Broadcasts a magic packet for `mac`.
    async fn send(&self, mac: &MacAddress) -> Result<(), DomainError>;
}
