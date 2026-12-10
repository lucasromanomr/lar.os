use std::path::{Path, PathBuf};

use async_trait::async_trait;

use super::{RemoteMount, ShareKind};
use crate::DomainError;

/// Port: runs the network mounts under the volumes directory.
#[async_trait]
pub trait NetworkMounter: Send + Sync {
    /// Whether the mount helper for `kind` (`mount.cifs`, `mount.nfs`) is installed.
    async fn helper_installed(&self, kind: ShareKind) -> bool;

    /// Mounts `mount` under `<volumes>/<name>` (or a free variant of the name)
    /// and returns where it went. `reuse` is the folder of an earlier mount
    /// that is no longer live (after a reboot); it is used again when it is
    /// still an empty plain folder directly under the volumes directory.
    /// `Unavailable` when the helper is missing; any other failure carries
    /// the tool's message.
    async fn mount(&self, mount: &RemoteMount, reuse: Option<&Path>) -> Result<PathBuf, DomainError>;

    /// Unmounts a folder under the volumes directory and removes it when
    /// empty. When the share is busy (or the server is gone) it fails with
    /// `Conflict`, unless `force`, which detaches it lazily instead.
    async fn unmount(&self, at: &Path, force: bool) -> Result<(), DomainError>;
}
