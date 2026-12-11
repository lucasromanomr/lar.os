//! Port to the disks and images of machines.

use std::path::PathBuf;

use async_trait::async_trait;

use super::{HostArch, ReadyImage, VmName};
use crate::DomainError;
use crate::files::RelativePath;

/// Called with download progress, 0 to 100, or `None` while the size is unknown.
pub type ProgressFn<'a> = &'a (dyn Fn(Option<u8>) + Send + Sync);

/// Port: where machine disks live, and the installers in Files.
#[async_trait]
pub trait VmStorage: Send + Sync {
    /// The real path of an ISO in Files. Outside the files root is `Forbidden`.
    async fn iso(&self, path: &RelativePath) -> Result<PathBuf, DomainError>;
    /// Makes an empty qcow2 disk of `gib` for the machine.
    async fn blank_disk(&self, name: &VmName, gib: u32) -> Result<PathBuf, DomainError>;
    /// Downloads `image` for `arch`, unpacks it and grows it to `gib`.
    /// `unpacking` is called once the download is done.
    async fn image_disk(
        &self,
        name: &VmName,
        image: ReadyImage,
        arch: &HostArch,
        gib: u32,
        progress: ProgressFn<'_>,
        unpacking: &(dyn Fn() + Send + Sync),
    ) -> Result<PathBuf, DomainError>;
    /// Removes what was made for a machine that could not be finished.
    async fn discard(&self, name: &VmName);
}
