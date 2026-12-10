use async_trait::async_trait;

use super::{DiskAlert, DiskName, HealthStatus, NewDiskAlert};
use crate::DomainError;

/// Port: keeps disk alerts so they survive restarts and other features can read them.
#[async_trait]
pub trait AlertStore: Send + Sync {
    async fn record(&self, alert: NewDiskAlert) -> Result<DiskAlert, DomainError>;
    /// Newest first, at most `limit`.
    async fn recent(&self, limit: u32) -> Result<Vec<DiskAlert>, DomainError>;
    /// `NotFound` when there is no alert with that id.
    async fn dismiss(&self, id: i64) -> Result<(), DomainError>;
    /// The status of the newest alert of a disk: the last bad state known
    /// before this run of the server.
    async fn last_status(&self, disk: &DiskName) -> Result<Option<HealthStatus>, DomainError>;
}
