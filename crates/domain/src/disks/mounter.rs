use std::path::{Path, PathBuf};

use async_trait::async_trait;

use super::{DiskName, Filesystem, VolumeName};
use crate::DomainError;

/// Port: mounts partitions under the volumes directory and takes them out again.
#[async_trait]
pub trait Mounter: Send + Sync {
    /// Mounts `/dev/<partition>` at `<volumes>/<name>` (or a free variant of it)
    /// with `nosuid,nodev,noexec`, and returns where it went.
    async fn mount(
        &self,
        partition: &DiskName,
        fs: Filesystem,
        name: &VolumeName,
    ) -> Result<PathBuf, DomainError>;
    /// Unmounts a directory under the volumes directory and removes it when empty.
    async fn unmount(&self, mount_point: &Path) -> Result<(), DomainError>;
}
