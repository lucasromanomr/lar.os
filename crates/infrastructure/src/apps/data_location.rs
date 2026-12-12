//! Private app-specific disk choice. Never accept a mount path from a client.

use std::fs::File;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::disks::{BlockDeviceProbe, Disk, Filesystem};
use serde::{Deserialize, Serialize};

use super::data_copy::{child, copy, measure};
use super::local_app_files::{read_optional, write_atomic};
use crate::disks::LsblkProbe;

const RECORD: &str = "location.json";

#[derive(Debug, Serialize, Deserialize)]
struct Location {
    uuid: String,
    volume: String,
    nonce: u64,
}

impl Location {
    fn folder(&self, id: &AppId) -> String {
        format!("LarOS-{id}-{:016x}", self.nonce)
    }
}

/// Kept outside the app's Compose folder so an uninstall that keeps the data
/// does not lose the location. Included in app backups alongside the data.
pub(crate) fn record_dir(apps: &Path, id: &AppId) -> PathBuf {
    apps.join(".locations").join(id.as_str())
}

pub(crate) async fn has_record(apps: &Path, id: &AppId) -> Result<bool, DomainError> {
    tokio::fs::try_exists(record_dir(apps, id).join(RECORD))
        .await
        .map_err(|_| unavailable())
}

fn unavailable() -> DomainError {
    DomainError::conflict("app_disk_missing", "mount the app's ext4 disk in Volumes")
}

fn failed(_: std::io::Error) -> DomainError {
    DomainError::conflict(
        "app_data_copy_failed",
        "could not copy and verify the managed data",
    )
}

fn disk(disks: &[Disk], root: &Path, uuid: &str) -> Result<(String, PathBuf), DomainError> {
    let volumes = root.join("Volumes");
    let mut partitions = disks
        .iter()
        .filter(|d| !d.holds_any(&[root.to_owned(), PathBuf::from("/")]))
        .flat_map(|d| &d.partitions)
        .filter(|p| p.uuid.as_deref() == Some(uuid));
    let part = partitions.next().ok_or_else(unavailable)?;
    if partitions.next().is_some()
        || part.filesystem() != Some(Filesystem::Ext4)
        || !part.is_mounted_in(&volumes)
    {
        return Err(unavailable());
    }
    let name = part
        .mount_point
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .filter(|name| !name.contains(['$', ':']) && !name.chars().any(char::is_control))
        .ok_or_else(unavailable)?;
    Ok((name.to_owned(), PathBuf::from(format!("/dev/{}", part.name))))
}

/// Compare the *open* mount with the probed block device. A leftover empty
/// mount point or an unplug between enumeration and opening cannot pass.
fn pin(root: &Path, volume: &str, device: &Path) -> std::io::Result<(File, File)> {
    let files = File::open(root)?;
    let volumes = child(&files, "Volumes")?;
    let mounted = child(&volumes, volume)?;
    let dev = mounted.metadata()?.dev();
    if dev == volumes.metadata()?.dev() || dev != std::fs::metadata(device)?.rdev() {
        return Err(std::io::ErrorKind::NotFound.into());
    }
    Ok((files, mounted))
}

pub(crate) async fn active(apps: &Path, root: &Path, id: &AppId) -> Result<Option<PathBuf>, DomainError> {
    let Some(text) = read_optional(&record_dir(apps, id).join(RECORD)).await? else {
        return Ok(None);
    };
    let loc: Location = serde_json::from_str(&text).map_err(|_| unavailable())?;
    let (volume, device) = disk(&LsblkProbe.disks().await?, root, &loc.uuid)?;
    if loc.volume != volume {
        return Err(unavailable());
    }
    let root = root.to_owned();
    let name = loc.folder(id);
    let path = root.join("Volumes").join(&volume).join(&name).join("data");
    tokio::task::spawn_blocking(move || {
        let (_, mount) = pin(&root, &volume, &device)?;
        let data = child(&child(&mount, &name)?, "data")?;
        if data.metadata()?.dev() != mount.metadata()?.dev() {
            return Err(std::io::ErrorKind::NotFound.into());
        }
        Ok::<_, std::io::Error>(())
    })
    .await
    .map_err(|_| unavailable())?
    .map_err(|_| unavailable())?;
    Ok(Some(path))
}

pub(super) async fn transfer(
    apps: &Path,
    root: &Path,
    id: &AppId,
    uuid: &str,
    commit: bool,
) -> Result<(), DomainError> {
    let dir = record_dir(apps, id);
    if read_optional(&dir.join(RECORD)).await?.is_some() {
        return Err(DomainError::conflict(
            "app_data_moved",
            "the data already lives on another disk",
        ));
    }
    let (volume, device) = disk(&LsblkProbe.disks().await?, root, uuid)?;
    let mut nonce = [0; 8];
    getrandom::fill(&mut nonce).map_err(|e| DomainError::external("random source", e))?;
    let location = Location {
        uuid: uuid.to_owned(),
        volume: volume.clone(),
        nonce: u64::from_le_bytes(nonce),
    };
    let (root, id, name) = (root.to_owned(), id.clone(), location.folder(id));
    tokio::task::spawn_blocking(move || {
        let (files, mounted) = pin(&root, &volume, &device).map_err(|_| unavailable())?;
        let src = child(&files, "AppData")
            .and_then(|d| child(&d, id.as_str()))
            .map_err(failed)?;
        if src.metadata().map_err(failed)?.dev() == mounted.metadata().map_err(failed)?.dev() {
            return Err(unavailable());
        }
        let bytes = measure(&src).map_err(failed)?;
        let stat = rustix::fs::fstatvfs(&mounted).map_err(|_| unavailable())?;
        if stat.f_flag.contains(rustix::fs::StatVfsMountFlags::RDONLY) {
            return Err(unavailable());
        }
        if stat.f_bavail.saturating_mul(stat.f_frsize) < bytes {
            return Err(DomainError::conflict(
                "app_disk_full",
                "the disk needs more free space",
            ));
        }
        if commit {
            copy(&src, &mounted, &name).map_err(failed)?;
        }
        Ok(())
    })
    .await
    .map_err(|e| DomainError::external("app storage", e))??;
    if commit {
        let text = serde_json::to_string(&location).map_err(|e| DomainError::external("app storage", e))?;
        write_atomic(&dir, RECORD, &text).await?;
    }
    Ok(())
}

pub(super) async fn restore(apps: &Path, id: &AppId) -> Result<(), DomainError> {
    tokio::fs::remove_file(record_dir(apps, id).join(RECORD))
        .await
        .map_err(|e| DomainError::external("app storage", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lar_domain::disks::{DiskName, Partition, Transport};

    #[test]
    fn checks_filesystem_uuid_and_mount_boundary() {
        let mut disks = vec![Disk {
            name: DiskName::parse("sdb").unwrap(),
            model: None,
            serial: None,
            size_bytes: 1024,
            transport: Transport::Usb,
            rotational: false,
            removable: true,
            partitions: vec![Partition {
                name: DiskName::parse("sdb1").unwrap(),
                fs_type: Some("ext4".into()),
                label: None,
                uuid: Some("uuid".into()),
                size_bytes: 1024,
                mount_point: Some("/DATA/Volumes/Disk".into()),
                other_mounts: vec![],
                total_bytes: None,
                used_bytes: None,
            }],
        }];
        let root = Path::new("/DATA");
        assert_eq!(disk(&disks, root, "uuid").unwrap().0, "Disk");
        assert!(disk(&disks, root, "other").is_err());
        disks[0].partitions[0].fs_type = Some("exfat".into());
        assert!(disk(&disks, root, "uuid").is_err());
        disks[0].partitions[0].fs_type = Some("ext4".into());
        disks[0].partitions[0].mount_point = Some("/DATA/VolumesExtra/Disk".into());
        assert!(disk(&disks, root, "uuid").is_err());
    }

    #[tokio::test]
    async fn an_unreadable_choice_never_falls_back_to_the_original() {
        let tmp = tempfile::tempdir().unwrap();
        let id = AppId::parse("web").unwrap();
        assert!(active(tmp.path(), tmp.path(), &id).await.unwrap().is_none());
        write_atomic(&record_dir(tmp.path(), &id), RECORD, "broken")
            .await
            .unwrap();
        assert!(active(tmp.path(), tmp.path(), &id).await.is_err());
        restore(tmp.path(), &id).await.unwrap();
        assert!(active(tmp.path(), tmp.path(), &id).await.unwrap().is_none());
    }
}
