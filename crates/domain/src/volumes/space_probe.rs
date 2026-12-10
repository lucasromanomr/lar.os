use std::path::Path;

use async_trait::async_trait;

use crate::DomainError;

/// Size and use of a mounted filesystem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpaceUsage {
    pub total_bytes: u64,
    pub used_bytes: u64,
}

/// Port: asks the kernel how full the filesystem mounted at a path is.
#[async_trait]
pub trait SpaceProbe: Send + Sync {
    /// `None` when the filesystem does not answer in time (a dead network share).
    async fn usage(&self, mount_point: &Path) -> Result<Option<SpaceUsage>, DomainError>;
}
