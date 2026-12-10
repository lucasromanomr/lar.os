use std::path::PathBuf;

use async_trait::async_trait;

use super::{AppId, RenderSettings};
use crate::DomainError;

/// Port: where an installed app's compose files and data live on disk.
#[async_trait]
pub trait AppFiles: Send + Sync {
    /// Saves the store's compose file as Lar runs it: variables filled in,
    /// `/DATA` host paths moved under the files root, published ports changed
    /// as `settings` says. Returns the files to hand to Compose.
    async fn write(
        &self,
        app: &AppId,
        compose: &str,
        settings: &RenderSettings,
    ) -> Result<Vec<PathBuf>, DomainError>;
    /// The files `write` saved, in the same order; empty when there are none.
    async fn files(&self, app: &AppId) -> Result<Vec<PathBuf>, DomainError>;
    /// Removes the saved compose files. Missing files are fine.
    async fn remove(&self, app: &AppId) -> Result<(), DomainError>;
    /// Removes the app's data folder (`AppData/<id>` under the files root). Missing is fine.
    async fn remove_data(&self, app: &AppId) -> Result<(), DomainError>;
}
