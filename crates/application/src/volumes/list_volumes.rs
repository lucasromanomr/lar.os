use std::path::PathBuf;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::cloud_drives::{CloudDriveRepository, CloudMounter, ProcessState};
use lar_domain::disks::BlockDeviceProbe;
use lar_domain::files::RelativePath;
use lar_domain::remote_mounts::{MountTable, RemoteMountRepository, ShareKind};
use lar_domain::volumes::{SpaceProbe, Volume, VolumeKind, relative_to_root};

/// Use case: what is plugged in or mounted under `Volumes/`.
#[derive(Clone)]
pub struct ListVolumes {
    disks: Arc<dyn BlockDeviceProbe>,
    remotes: Arc<dyn RemoteMountRepository>,
    table: Arc<dyn MountTable>,
    space: Arc<dyn SpaceProbe>,
    files_root: PathBuf,
    volumes_dir: PathBuf,
    cloud: Option<CloudSource>,
}

/// Where cloud drives come from, when the feature is wired in.
#[derive(Clone)]
struct CloudSource {
    drives: Arc<dyn CloudDriveRepository>,
    mounter: Arc<dyn CloudMounter>,
}

impl std::fmt::Debug for ListVolumes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListVolumes").finish_non_exhaustive()
    }
}

impl ListVolumes {
    /// `files_root` and `volumes_dir` are real (canonical) paths.
    pub fn new(
        disks: Arc<dyn BlockDeviceProbe>,
        remotes: Arc<dyn RemoteMountRepository>,
        table: Arc<dyn MountTable>,
        space: Arc<dyn SpaceProbe>,
        files_root: PathBuf,
        volumes_dir: PathBuf,
    ) -> Self {
        Self {
            disks,
            remotes,
            table,
            space,
            files_root,
            volumes_dir,
            cloud: None,
        }
    }

    /// Also lists the cloud drives (mounted while their rclone process runs).
    pub fn with_cloud_drives(
        mut self,
        drives: Arc<dyn CloudDriveRepository>,
        mounter: Arc<dyn CloudMounter>,
    ) -> Self {
        self.cloud = Some(CloudSource { drives, mounter });
        self
    }

    /// Mounted USB partitions (with lsblk's sizes) and every saved SMB/NFS
    /// mount, mounted or not (sizes asked of the kernel while mounted), by name.
    pub async fn execute(&self) -> Result<Vec<Volume>, DomainError> {
        let mut volumes = Vec::new();
        for disk in self.disks.disks().await? {
            for part in disk
                .partitions
                .iter()
                .filter(|p| p.is_mounted_in(&self.volumes_dir))
            {
                let Some(at) = &part.mount_point else { continue };
                let Some(path) = relative_to_root(&self.files_root, at) else {
                    continue;
                };
                volumes.push(Volume {
                    name: path.name().unwrap_or_default().to_owned(),
                    path,
                    kind: VolumeKind::Usb,
                    mounted: true,
                    total_bytes: part.total_bytes,
                    used_bytes: part.used_bytes,
                });
            }
        }
        let mut live = self.table.mounted(ShareKind::Smb).await?;
        live.extend(self.table.mounted(ShareKind::Nfs).await?);
        for mount in self.remotes.list().await? {
            let at = mount.mount_point.filter(|at| live.contains(at));
            let usage = match &at {
                Some(at) => self.space.usage(at).await?,
                None => None,
            };
            let path = at
                .as_deref()
                .and_then(|at| relative_to_root(&self.files_root, at))
                .map_or_else(|| default_path(mount.spec.name.as_str()), Ok)?;
            volumes.push(Volume {
                name: mount.spec.name.as_str().to_owned(),
                path,
                kind: match mount.spec.kind() {
                    ShareKind::Smb => VolumeKind::Smb,
                    ShareKind::Nfs => VolumeKind::Nfs,
                },
                mounted: at.is_some(),
                total_bytes: usage.map(|u| u.total_bytes),
                used_bytes: usage.map(|u| u.used_bytes),
            });
        }
        if let Some(cloud) = &self.cloud {
            volumes.extend(self.cloud_volumes(cloud).await?);
        }
        volumes.sort_by_cached_key(|v| v.name.to_lowercase());
        Ok(volumes)
    }
}

impl ListVolumes {
    /// Every cloud drive; sizes (the account's quota, as rclone reports it) while mounted.
    async fn cloud_volumes(&self, cloud: &CloudSource) -> Result<Vec<Volume>, DomainError> {
        let live = cloud.mounter.live_mounts().await?;
        let mut out = Vec::new();
        for drive in cloud.drives.list().await? {
            let running = cloud.mounter.process_state(drive.id) == ProcessState::Running;
            let at = drive.mount_point.filter(|at| running && live.contains(at));
            let usage = match &at {
                Some(at) => self.space.usage(at).await?,
                None => None,
            };
            let path = at
                .as_deref()
                .and_then(|at| relative_to_root(&self.files_root, at))
                .map_or_else(|| default_path(drive.spec.name.as_str()), Ok)?;
            out.push(Volume {
                name: drive.spec.name.as_str().to_owned(),
                path,
                kind: VolumeKind::Cloud,
                mounted: at.is_some(),
                total_bytes: usage.map(|u| u.total_bytes),
                used_bytes: usage.map(|u| u.used_bytes),
            });
        }
        Ok(out)
    }
}

/// Where an unmounted share will appear once mounted.
fn default_path(name: &str) -> Result<RelativePath, DomainError> {
    RelativePath::parse(&format!("Volumes/{name}"))
}

#[cfg(test)]
mod tests;
