//! Port: unpacking a downloaded package safely.

use std::path::{Path, PathBuf};

use async_trait::async_trait;

use crate::DomainError;

/// Unpacks a verified archive next to it.
#[async_trait]
pub trait PackageUnpacker: Send + Sync {
    /// Unpacks `archive`, whose entries must all sit below `top_dir`, and
    /// returns the unpacked `top_dir`. Anything that would land outside
    /// (absolute paths, `..`, links pointing out) is `update_package_invalid`.
    async fn unpack(&self, archive: &Path, top_dir: &str) -> Result<PathBuf, DomainError>;
}
