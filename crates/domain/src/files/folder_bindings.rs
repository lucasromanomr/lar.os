//! A folder used by an installed app must keep its path, including its ancestors.

use async_trait::async_trait;

use super::RelativePath;
use crate::DomainError;

/// Port for the current app mounts in a Files view.
#[async_trait]
pub trait FolderBindings: Send + Sync {
    /// Names of installed apps using this path or a path below it.
    async fn mounted_by(&self, path: &RelativePath) -> Result<Vec<String>, DomainError>;

    /// Refuse a relocation without disclosing app names to members.
    async fn require_unbound(&self, path: &RelativePath) -> Result<(), DomainError> {
        if self.mounted_by(path).await?.is_empty() {
            return Ok(());
        }
        Err(DomainError::conflict(
            "folder_in_use_by_app",
            "an installed app needs this path",
        ))
    }
}
