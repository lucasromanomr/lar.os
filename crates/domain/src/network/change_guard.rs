use std::time::Duration;

use async_trait::async_trait;

use super::{Checkpoint, InterfaceName};
use crate::DomainError;

/// Port: a restore point the network manager rolls back to by itself after
/// `rollback_after` unless it is confirmed. Survives a crash of this process.
#[async_trait]
pub trait ChangeGuard: Send + Sync {
    /// Snapshots `devices` (all devices when empty).
    async fn create(
        &self,
        devices: &[InterfaceName],
        rollback_after: Duration,
    ) -> Result<Checkpoint, DomainError>;
    /// Keeps the changes made since the checkpoint. `NotFound` if it no longer exists
    /// (already rolled back).
    async fn confirm(&self, checkpoint: &Checkpoint) -> Result<(), DomainError>;
    /// Restores the snapshot now.
    async fn rollback(&self, checkpoint: &Checkpoint) -> Result<(), DomainError>;
}
