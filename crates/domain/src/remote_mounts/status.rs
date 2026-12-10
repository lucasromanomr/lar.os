use std::path::{Path, PathBuf};

use super::{RemoteMount, ShareKind};

/// How a remote mount is doing right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MountStatus {
    /// In the live mount table at this path.
    Mounted(PathBuf),
    /// Not mounted, and nothing went wrong the last time.
    Unmounted,
    /// Not mounted because `mount.cifs` / `mount.nfs` is not installed.
    HelperMissing(ShareKind),
    /// Not mounted; the last attempt failed with this message.
    Failed(String),
}

impl MountStatus {
    /// Combines what is known about `mount`:
    /// - `live`: mount points of network filesystems of its kind in the mount table,
    /// - `helper_installed`: whether its mount helper exists,
    /// - `last_error`: why the last attempt failed, if it did.
    ///
    /// Mounted wins over everything; a stored mount point that is no longer
    /// in the table (after a reboot) counts as unmounted.
    pub fn resolve(
        mount: &RemoteMount,
        live: &[PathBuf],
        helper_installed: bool,
        last_error: Option<&str>,
    ) -> Self {
        if let Some(at) = mount.mount_point.as_deref().filter(|at| is_live(live, at)) {
            return Self::Mounted(at.to_path_buf());
        }
        if !helper_installed {
            return Self::HelperMissing(mount.spec.kind());
        }
        match last_error {
            Some(e) => Self::Failed(e.to_owned()),
            None => Self::Unmounted,
        }
    }

    /// Whether the share is mounted.
    pub fn is_mounted(&self) -> bool {
        matches!(self, Self::Mounted(_))
    }
}

fn is_live(live: &[PathBuf], at: &Path) -> bool {
    live.iter().any(|p| p == at)
}

#[cfg(test)]
mod tests {
    use super::super::{RemoteMountInput, RemoteMountSpec};
    use super::*;

    fn mount(at: Option<&str>) -> RemoteMount {
        RemoteMount {
            id: 1,
            spec: RemoteMountSpec::parse(RemoteMountInput {
                name: "NAS".into(),
                kind: ShareKind::Nfs,
                host: "nas".into(),
                share: "/srv".into(),
                username: None,
                password: None,
                version: None,
                read_only: false,
                auto_mount: false,
            })
            .unwrap(),
            mount_point: at.map(PathBuf::from),
        }
    }

    #[test]
    fn mounted_only_when_the_table_says_so() {
        let live = vec![PathBuf::from("/DATA/Volumes/NAS")];
        assert_eq!(
            MountStatus::resolve(&mount(Some("/DATA/Volumes/NAS")), &live, false, Some("old")),
            MountStatus::Mounted("/DATA/Volumes/NAS".into())
        );
        // Stale after a reboot.
        assert_eq!(
            MountStatus::resolve(&mount(Some("/DATA/Volumes/NAS 2")), &live, true, None),
            MountStatus::Unmounted
        );
    }

    #[test]
    fn missing_helper_then_last_error() {
        assert_eq!(
            MountStatus::resolve(&mount(None), &[], false, Some("x")),
            MountStatus::HelperMissing(ShareKind::Nfs)
        );
        assert_eq!(
            MountStatus::resolve(&mount(None), &[], true, Some("no route to host")),
            MountStatus::Failed("no route to host".into())
        );
    }
}
