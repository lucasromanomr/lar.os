use std::path::PathBuf;

use super::RemoteMountSpec;

/// Database id of a remote mount.
pub type RemoteMountId = i64;

/// A saved remote mount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteMount {
    pub id: RemoteMountId,
    pub spec: RemoteMountSpec,
    /// Where the LarOS last mounted it (`/DATA/Volumes/NAS`). Survives restarts,
    /// so it may be stale after a reboot: [`MountStatus`](super::MountStatus)
    /// checks the live mount table before calling it mounted.
    pub mount_point: Option<PathBuf>,
}
