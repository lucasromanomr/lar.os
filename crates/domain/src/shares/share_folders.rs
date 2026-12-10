use async_trait::async_trait;

use crate::DomainError;
use crate::files::RelativePath;

/// Port: finds shared folders on disk, inside the files root.
#[async_trait]
pub trait ShareFolders: Send + Sync {
    /// The absolute, symlink-free location of `path`. It must be an existing
    /// folder: missing is `NotFound`, outside the files root (through a
    /// symlink) is `Forbidden`, a file is `Invalid`.
    async fn resolve(&self, path: &RelativePath) -> Result<String, DomainError>;
}
