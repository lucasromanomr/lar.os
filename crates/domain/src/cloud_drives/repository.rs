use std::path::Path;

use async_trait::async_trait;

use super::{CloudDrive, CloudDriveId, CloudDriveSpec};
use crate::DomainError;

/// Port: saved cloud drives. Holds no secret: tokens live only in the
/// rclone config files ([`CloudConfigStore`](super::CloudConfigStore)).
#[async_trait]
pub trait CloudDriveRepository: Send + Sync {
    /// Every saved drive, by name.
    async fn list(&self) -> Result<Vec<CloudDrive>, DomainError>;
    /// One drive; `NotFound` when the id is unknown.
    async fn get(&self, id: CloudDriveId) -> Result<CloudDrive, DomainError>;
    /// Saves a new drive. `Conflict` when another one already has the name.
    async fn insert(&self, spec: &CloudDriveSpec) -> Result<CloudDrive, DomainError>;
    /// Replaces the settings of a drive. `Conflict` on a name clash.
    async fn update(&self, id: CloudDriveId, spec: &CloudDriveSpec) -> Result<CloudDrive, DomainError>;
    /// Records where the drive went (`None` after unmounting).
    async fn set_mount_point(&self, id: CloudDriveId, at: Option<&Path>) -> Result<(), DomainError>;
    /// Removes a drive; `NotFound` when the id is unknown.
    async fn delete(&self, id: CloudDriveId) -> Result<(), DomainError>;
}
