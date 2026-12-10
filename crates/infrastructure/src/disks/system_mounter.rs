use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::disks::{DiskName, Filesystem, Mounter, VolumeName};

use super::command::run_pinned;
use super::detach::{Detach, detach};
use super::pinned_dir::{CHILD_TARGET, PinnedDir, remove_dir};

const LIMIT: Duration = Duration::from_secs(30);
/// Nothing on an outside disk may run as a program or act as a device node here.
const OPTIONS: &str = "nosuid,nodev,noexec";

/// Mounts with `mount` and detaches with `umount2` under one volumes
/// directory (`<files root>/Volumes`), holding the folder by descriptor in
/// between (see [`super::pinned_dir`]).
#[derive(Debug)]
pub struct SystemMounter {
    volumes: PathBuf,
}

impl SystemMounter {
    /// `volumes` should be absolute; it is created on first mount.
    pub fn new(volumes: PathBuf) -> Self {
        Self { volumes }
    }

    fn owns(&self, dir: &Path) -> bool {
        dir.parent() == Some(self.volumes.as_path())
    }
}

/// `mount` arguments: the folder is the descriptor the child inherits, and
/// `--no-canonicalize` keeps `mount` from turning it back into a path.
fn mount_args(fs: Filesystem, device: &str) -> [&str; 7] {
    [
        "--no-canonicalize",
        "-t",
        fs.as_str(),
        "-o",
        OPTIONS,
        device,
        CHILD_TARGET,
    ]
}

#[async_trait]
impl Mounter for SystemMounter {
    async fn mount(
        &self,
        partition: &DiskName,
        fs: Filesystem,
        name: &VolumeName,
    ) -> Result<PathBuf, DomainError> {
        let dir = PinnedDir::claim(&self.volumes, name.as_str()).await?;
        let device = format!("/dev/{partition}");
        let result = match run_pinned("mount", mount_args(fs, &device), LIMIT, dir.fd()).await {
            Ok(out) if out.code == Some(0) => return Ok(dir.path().to_path_buf()),
            Ok(out) => DomainError::external("mount", out.stderr),
            Err(e) => e,
        };
        // Best effort: the folder is ours and empty; failing to remove it leaves a stray folder.
        dir.remove().await;
        Err(result)
    }

    async fn unmount(&self, mount_point: &Path) -> Result<(), DomainError> {
        if !self.owns(mount_point) {
            return Err(DomainError::Forbidden);
        }
        match detach(&self.volumes, mount_point, false, LIMIT).await? {
            Detach::Done => {}
            Detach::Busy => return Err(DomainError::Conflict("the volume is in use".into())),
            Detach::NoAnswer => return Err(DomainError::external("umount", "no answer")),
        }
        // Only an empty directory goes; anything left in it stays for a person to look at.
        remove_dir(&self.volumes, mount_point).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(s: &str) -> VolumeName {
        VolumeName::from_label(Some(s), &DiskName::parse("sda1").unwrap())
    }

    #[test]
    fn mounts_on_the_inherited_folder_without_canonicalizing() {
        let args = mount_args(Filesystem::Ext4, "/dev/sda1");
        assert_eq!(args[0], "--no-canonicalize");
        assert_eq!(args[6], "/proc/self/fd/3");
    }

    #[tokio::test]
    async fn failed_mount_removes_its_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let volumes = tmp.path().join("Volumes");
        let m = SystemMounter::new(volumes.clone());
        let part = DiskName::parse("larnosuchdisk1").unwrap();
        // The device does not exist, so mount fails (or is missing): either way, an error.
        assert!(m.mount(&part, Filesystem::Ext4, &volume("Photos")).await.is_err());
        assert!(!volumes.join("Photos").exists());
    }

    #[tokio::test]
    async fn unmount_refuses_paths_outside_volumes() {
        let m = SystemMounter::new("/DATA/Volumes".into());
        for p in ["/", "/DATA", "/DATA/Volumes", "/DATA/Volumes/a/b", "/mnt/usb"] {
            let e = m.unmount(Path::new(p)).await.unwrap_err();
            assert!(matches!(e, DomainError::Forbidden), "{p}");
        }
    }
}
