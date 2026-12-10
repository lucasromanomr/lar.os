use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::disks::{DiskName, Filesystem, Mounter, VolumeName};

use super::command::run;

const LIMIT: Duration = Duration::from_secs(30);
/// Nothing on an outside disk may run as a program or act as a device node here.
const OPTIONS: &str = "nosuid,nodev,noexec";
/// `Photos`, `Photos 2` ... `Photos 99`.
const MAX_SUFFIX: u32 = 99;

/// Mounts with `mount`/`umount` under one volumes directory (`<files root>/Volumes`).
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

/// Creates a fresh directory for `name` under `volumes`, adding a number when
/// the name is taken. `create_dir` fails on anything already there (including
/// a symlink), so the directory is always a new one of ours. Shared with
/// remote mounts, so USB and network mounts can never end up in one folder.
/// `name` must already be one safe path component (`VolumeName`, `MountName`).
pub(crate) async fn claim_dir(volumes: &Path, name: &str) -> Result<PathBuf, DomainError> {
    tokio::fs::create_dir_all(volumes)
        .await
        .map_err(|e| DomainError::external("volumes directory", e))?;
    let meta = tokio::fs::symlink_metadata(volumes)
        .await
        .map_err(|e| DomainError::external("volumes directory", e))?;
    if !meta.is_dir() {
        return Err(DomainError::external(
            "volumes directory",
            "not a plain directory",
        ));
    }
    for n in 1..=MAX_SUFFIX {
        let dir = match n {
            1 => volumes.join(name),
            n => volumes.join(format!("{name} {n}")),
        };
        match tokio::fs::create_dir(&dir).await {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(DomainError::external("volumes directory", e)),
        }
    }
    Err(DomainError::Conflict(format!("too many volumes named {name}")))
}

#[async_trait]
impl Mounter for SystemMounter {
    async fn mount(
        &self,
        partition: &DiskName,
        fs: Filesystem,
        name: &VolumeName,
    ) -> Result<PathBuf, DomainError> {
        let dir = claim_dir(&self.volumes, name.as_str()).await?;
        let device = format!("/dev/{partition}");
        let args = [
            "-t".as_ref(),
            fs.as_str().as_ref(),
            "-o".as_ref(),
            OPTIONS.as_ref(),
            device.as_ref(),
            dir.as_os_str(),
        ];
        let result = match run("mount", args, LIMIT).await {
            Ok(out) if out.code == Some(0) => Ok(dir.clone()),
            Ok(out) => Err(DomainError::external("mount", out.stderr)),
            Err(e) => Err(e),
        };
        if result.is_err() {
            // Best effort: the directory is ours and empty; failing to remove it leaves a stray folder.
            let _ = tokio::fs::remove_dir(&dir).await;
        }
        result
    }

    async fn unmount(&self, mount_point: &Path) -> Result<(), DomainError> {
        if !self.owns(mount_point) {
            return Err(DomainError::Forbidden);
        }
        let out = run("umount", [mount_point], LIMIT).await?;
        if out.code != Some(0) {
            return Err(if out.stderr.contains("busy") {
                DomainError::Conflict("the volume is in use".into())
            } else {
                DomainError::external("umount", out.stderr)
            });
        }
        // Only an empty directory goes; anything left in it stays for a person to look at.
        let _ = tokio::fs::remove_dir(mount_point).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(s: &str) -> VolumeName {
        VolumeName::from_label(Some(s), &DiskName::parse("sda1").unwrap())
    }

    #[tokio::test]
    async fn claims_a_free_name() {
        let tmp = tempfile::tempdir().unwrap();
        let volumes = tmp.path().join("Volumes");
        let first = claim_dir(&volumes, volume("Photos").as_str()).await.unwrap();
        let second = claim_dir(&volumes, volume("Photos").as_str()).await.unwrap();
        assert_eq!(first, volumes.join("Photos"));
        assert_eq!(second, volumes.join("Photos 2"));
        assert!(second.is_dir());
    }

    #[tokio::test]
    async fn never_reuses_a_symlink() {
        let tmp = tempfile::tempdir().unwrap();
        let volumes = tmp.path().join("Volumes");
        std::fs::create_dir(&volumes).unwrap();
        std::os::unix::fs::symlink("/etc", volumes.join("Photos")).unwrap();
        let dir = claim_dir(&volumes, volume("Photos").as_str()).await.unwrap();
        assert_eq!(dir, volumes.join("Photos 2"));
    }

    #[tokio::test]
    async fn refuses_a_symlinked_volumes_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let volumes = tmp.path().join("Volumes");
        std::os::unix::fs::symlink(tmp.path(), &volumes).unwrap();
        assert!(claim_dir(&volumes, volume("x").as_str()).await.is_err());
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
