use std::path::PathBuf;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::disks::{BlockDeviceProbe, DiskName, Mounter, VolumeName};

use super::{MountLock, find_partition};

/// Use case: mount a partition of a removable or USB disk under `Volumes/`.
#[derive(Clone)]
pub struct MountPartition {
    probe: Arc<dyn BlockDeviceProbe>,
    mounter: Arc<dyn Mounter>,
    lock: MountLock,
    protected: Arc<[PathBuf]>,
}

impl std::fmt::Debug for MountPartition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MountPartition").finish_non_exhaustive()
    }
}

impl MountPartition {
    /// `protected`: paths whose disk must never be touched (`/`, data dir, files root).
    pub fn new(
        probe: Arc<dyn BlockDeviceProbe>,
        mounter: Arc<dyn Mounter>,
        lock: MountLock,
        protected: Vec<PathBuf>,
    ) -> Self {
        Self {
            probe,
            mounter,
            lock,
            protected: protected.into(),
        }
    }

    /// Returns where the partition was mounted.
    pub async fn execute(&self, name: &str) -> Result<PathBuf, DomainError> {
        let name = DiskName::parse(name)?;
        // Held until `mount` returns: the listing below must still be true when we act on it.
        let _guard = self.lock.acquire().await;
        let disks = self.probe.disks().await?;
        let (disk, partition) = find_partition(&disks, &name)
            .ok_or_else(|| DomainError::NotFound(format!("partition {name}")))?;
        if !disk.is_external() || disk.holds_any(&self.protected) {
            return Err(DomainError::Forbidden);
        }
        if let Some(at) = &partition.mount_point {
            return Err(DomainError::Conflict(format!(
                "{name} is already mounted at {}",
                at.display()
            )));
        }
        let fs = partition
            .filesystem()
            .ok_or_else(|| DomainError::Invalid(format!("{name} has no filesystem the LarOS can mount")))?;
        let volume = VolumeName::from_label(partition.label.as_deref(), &name);
        self.mounter.mount(&name, fs, &volume).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::disks::Transport;

    use super::super::fakes::{FakeMounter, FakeProbe, disk, nvme_root, part};
    use super::*;

    fn setup(disks: Vec<lar_domain::disks::Disk>) -> (MountPartition, Arc<FakeMounter>) {
        let probe = Arc::new(FakeProbe::new(disks));
        let mounter = Arc::new(FakeMounter::new(probe.clone()));
        let uc = MountPartition::new(
            probe,
            mounter.clone(),
            MountLock::default(),
            vec!["/".into(), "/var/lib/lar".into()],
        );
        (uc, mounter)
    }

    #[tokio::test]
    async fn mounts_a_usb_partition_by_label() {
        let (uc, mounter) = setup(vec![nvme_root(), disk("sda", false)]);
        let at = uc.execute("sda1").await.unwrap();
        assert_eq!(at, PathBuf::from("/DATA/Volumes/Photos"));
        assert_eq!(mounter.calls(), vec!["mount sda1 exfat Photos"]);
    }

    #[tokio::test]
    async fn refuses_internal_and_system_disks() {
        let mut sata = disk("sdb", false);
        sata.transport = Transport::Sata;
        let mut usb_root = disk("sdc", true);
        usb_root.partitions.push(part("sdc2", Some("/")));
        let (uc, mounter) = setup(vec![nvme_root(), sata, usb_root]);
        for n in ["sdb1", "sdc1", "nvme0n1p1"] {
            assert!(matches!(uc.execute(n).await, Err(DomainError::Forbidden)), "{n}");
        }
        assert!(mounter.calls().is_empty());
    }

    #[tokio::test]
    async fn rejects_bad_unknown_mounted_and_unformatted() {
        let mut stick = disk("sdb", true);
        stick.partitions[0].fs_type = Some("crypto_LUKS".into());
        let mut mounted = disk("sdc", true);
        mounted.partitions[0].mount_point = Some("/media/x".into());
        let (uc, mounter) = setup(vec![stick, mounted]);
        assert!(matches!(
            uc.execute("/dev/sdb1").await,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(uc.execute("sdz1").await, Err(DomainError::NotFound(_))));
        assert!(matches!(uc.execute("sdb1").await, Err(DomainError::Invalid(_))));
        assert!(matches!(uc.execute("sdc1").await, Err(DomainError::Conflict(_))));
        assert!(mounter.calls().is_empty());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_requests_mount_once() {
        let (uc, mounter) = setup(vec![disk("sda", true)]);
        let tasks: Vec<_> = (0..8)
            .map(|_| {
                let uc = uc.clone();
                tokio::spawn(async move { uc.execute("sda1").await })
            })
            .collect();
        let mut ok = 0;
        let mut conflicts = 0;
        for t in tasks {
            match t.await.unwrap() {
                Ok(_) => ok += 1,
                Err(DomainError::Conflict(_)) => conflicts += 1,
                Err(e) => panic!("unexpected {e}"),
            }
        }
        assert_eq!((ok, conflicts), (1, 7));
        assert_eq!(mounter.calls().len(), 1);
    }
}
