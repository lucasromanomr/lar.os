use async_trait::async_trait;

use super::CloudDriveId;
use crate::DomainError;

/// Port: the root-only rclone config file of each drive, which holds its
/// OAuth token. One file per drive, because rclone rewrites the file itself
/// whenever it refreshes the token; a shared file would let two processes
/// overwrite each other's fresh tokens.
#[async_trait]
pub trait CloudConfigStore: Send + Sync {
    /// Whether the drive has a config (that is, an account is connected).
    async fn exists(&self, id: CloudDriveId) -> Result<bool, DomainError>;
    /// Replaces the config atomically, readable by root only.
    async fn write(&self, id: CloudDriveId, text: &str) -> Result<(), DomainError>;
    /// Deletes the config and the drive's cache folder, if there are any.
    async fn remove(&self, id: CloudDriveId) -> Result<(), DomainError>;
}
