use std::path::PathBuf;

use async_trait::async_trait;

use super::AppId;
use crate::DomainError;

/// Port: runs Docker Compose on an app's project (`lar-<id>`) and files.
/// Answers `DomainError::Unavailable` when Docker Compose is missing.
#[async_trait]
pub trait ComposeRunner: Send + Sync {
    /// Downloads the images the files name.
    async fn pull(&self, app: &AppId, files: &[PathBuf]) -> Result<(), DomainError>;
    /// Creates or updates the containers and starts them in the background.
    async fn up(&self, app: &AppId, files: &[PathBuf]) -> Result<(), DomainError>;
    /// Stops and removes the containers and networks; named volumes too when `remove_volumes`.
    /// With no files, works from the project name alone.
    async fn down(&self, app: &AppId, files: &[PathBuf], remove_volumes: bool) -> Result<(), DomainError>;
}
