use std::path::{Path, PathBuf};

use async_trait::async_trait;

use super::{CloudDrive, CloudDriveId, ProcessState};
use crate::DomainError;

/// Port: runs `rclone mount` for each mounted drive under the volumes
/// directory, as a supervised child process.
#[async_trait]
pub trait CloudMounter: Send + Sync {
    /// Packages whose programs are missing (`rclone`, `fuse3`); empty when
    /// everything is installed.
    async fn missing_helpers(&self) -> Vec<&'static str>;

    /// Mount points of rclone filesystems in the live mount table.
    async fn live_mounts(&self) -> Result<Vec<PathBuf>, DomainError>;

    /// What the drive's mount process is doing.
    fn process_state(&self, id: CloudDriveId) -> ProcessState;

    /// Mounts the drive under `<volumes>/<name>` (or a free variant of the
    /// name) and returns the folder once the mount is live. `reuse` is the
    /// folder of an earlier mount; it is used again when it is still ours and
    /// empty (a dead mount left on it is detached first). From then on the
    /// process is restarted with back-off if it crashes. A process that fails
    /// before the mount is live is not restarted: the call fails with its
    /// message. `Unavailable` when a helper is missing.
    async fn mount(&self, drive: &CloudDrive, reuse: Option<&Path>) -> Result<PathBuf, DomainError>;

    /// Stops the drive's process and unmounts `at` (which must be directly
    /// under the volumes directory), removing the folder when empty. When the
    /// drive is busy it fails with `Conflict`, unless `force`, which detaches
    /// it lazily. Also cleans up a dead mount left without a process.
    async fn unmount(&self, id: CloudDriveId, at: &Path, force: bool) -> Result<(), DomainError>;
}
