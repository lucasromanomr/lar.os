use std::path::PathBuf;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::disks::{BlockDeviceProbe, DiskName, Mounter};

use super::{MountLock, find_partition};

/// Use case: unmount a partition the LarOS mounted under `Volumes/`.
#[derive(Clone)]
pub struct UnmountPartition {
    probe: Arc<dyn BlockDeviceProbe>,
    mounter: Arc<dyn Mounter>,
    lock: MountLock,
    volumes_dir: PathBuf,
}

impl std::fmt::Debug for UnmountPartition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UnmountPartition").finish_non_exhaustive()
    }
}

impl UnmountPartition {
    pub fn new(
        probe: Arc<dyn BlockDeviceProbe>,
        mounter: Arc<dyn Mounter>,
        lock: MountLock,
        volumes_dir: PathBuf,
    ) -> Self {
        Self {
            probe,
            mounter,
            lock,
            volumes_dir,
        }
    }

    pub async fn execute(&self, name: &str) -> Result<(), DomainError> {
        let name = DiskName::parse(name)?;
        let _guard = self.lock.acquire().await;
        let disks = self.probe.disks().await?;
        let (_, partition) = find_partition(&disks, &name)
            .ok_or_else(|| DomainError::NotFound(format!("partition {name}")))?;
        let Some(at) = &partition.mount_point else {
            return Err(DomainError::Conflict(format!("{name} is not mounted")));
        };
        if !partition.is_mounted_in(&self.volumes_dir) {
            return Err(DomainError::Forbidden);
        }
        self.mounter.unmount(at).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeMounter, FakeProbe, disk, nvme_root};
    use super::*;

    fn setup(disks: Vec<lar_domain::disks::Disk>) -> (UnmountPartition, Arc<FakeMounter>) {
        let probe = Arc::new(FakeProbe::new(disks));
        let mounter = Arc::new(FakeMounter::new(probe.clone()));
        let uc = UnmountPartition::new(
            probe,
            mounter.clone(),
            MountLock::default(),
            "/DATA/Volumes".into(),
        );
        (uc, mounter)
    }

    #[tokio::test]
    async fn unmounts_what_the_lar_mounted() {
        let mut stick = disk("sda", true);
        stick.partitions[0].mount_point = Some("/DATA/Volumes/Photos".into());
        let (uc, mounter) = setup(vec![stick]);
        uc.execute("sda1").await.unwrap();
        assert_eq!(mounter.calls(), vec!["unmount /DATA/Volumes/Photos"]);
        // The fake cleared the mount point, so a second try finds nothing mounted.
        assert!(matches!(uc.execute("sda1").await, Err(DomainError::Conflict(_))));
    }

    #[tokio::test]
    async fn refuses_anything_outside_volumes() {
        let mut stick = disk("sda", true);
        stick.partitions[0].mount_point = Some("/media/usb".into());
        let (uc, mounter) = setup(vec![nvme_root(), stick]);
        assert!(matches!(
            uc.execute("nvme0n1p2").await,
            Err(DomainError::Forbidden)
        ));
        assert!(matches!(uc.execute("sda1").await, Err(DomainError::Forbidden)));
        assert!(matches!(uc.execute("a/b").await, Err(DomainError::Invalid(_))));
        assert!(mounter.calls().is_empty());
    }
}
