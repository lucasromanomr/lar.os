use async_trait::async_trait;

use super::PowerAction;
use crate::DomainError;

/// Port: the machine's power switch.
#[async_trait]
pub trait PowerControl: Send + Sync {
    /// Asks the operating system to restart or power off. Returns once the
    /// request was accepted; the machine goes down shortly after.
    async fn run(&self, action: PowerAction) -> Result<(), DomainError>;
}
