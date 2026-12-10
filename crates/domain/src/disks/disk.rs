use std::path::{Path, PathBuf};

use super::{DiskName, Filesystem};

/// How a disk is attached to the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Nvme,
    Sata,
    Usb,
    /// SD card or eMMC (`mmcblk*`).
    Sd,
    Other,
}

/// A physical drive and its partitions.
#[derive(Debug, Clone, PartialEq)]
pub struct Disk {
    pub name: DiskName,
    pub model: Option<String>,
    pub serial: Option<String>,
    pub size_bytes: u64,
    pub transport: Transport,
    pub rotational: bool,
    pub removable: bool,
    pub partitions: Vec<Partition>,
}

/// A partition, or the whole disk when it was formatted without a partition table.
#[derive(Debug, Clone, PartialEq)]
pub struct Partition {
    pub name: DiskName,
    pub fs_type: Option<String>,
    pub label: Option<String>,
    pub uuid: Option<String>,
    pub size_bytes: u64,
    pub mount_point: Option<PathBuf>,
    /// Every other place this partition, or a device stacked on it (LVM, LUKS,
    /// RAID), is mounted. Never shown; only used to recognise system disks.
    pub other_mounts: Vec<PathBuf>,
    /// Filesystem size and use; only known while mounted.
    pub total_bytes: Option<u64>,
    pub used_bytes: Option<u64>,
}

impl Disk {
    /// SD cards and eMMC have no SMART, so there is nothing to ask.
    pub fn has_smart(&self) -> bool {
        self.transport != Transport::Sd
    }

    /// Only disks a person plugs in and out are mounted by the LarOS.
    pub fn is_external(&self) -> bool {
        self.removable || self.transport == Transport::Usb
    }

    /// True when any partition is mounted at one of `paths` or above it, so the
    /// disk holds the system, the LarOS's data or the files root.
    pub fn holds_any(&self, paths: &[PathBuf]) -> bool {
        self.partitions
            .iter()
            .flat_map(|p| p.mount_point.iter().chain(&p.other_mounts))
            .any(|m| paths.iter().any(|path| path.starts_with(m)))
    }

    pub fn partition(&self, name: &DiskName) -> Option<&Partition> {
        self.partitions.iter().find(|p| &p.name == name)
    }
}

impl Partition {
    /// The filesystem the LarOS is willing to mount, if any.
    pub fn filesystem(&self) -> Option<Filesystem> {
        self.fs_type.as_deref().and_then(Filesystem::parse)
    }

    pub fn is_mounted_in(&self, dir: &Path) -> bool {
        self.mount_point.as_deref().and_then(Path::parent) == Some(dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(name: &str, mount: Option<&str>) -> Partition {
        Partition {
            name: DiskName::parse(name).unwrap(),
            fs_type: Some("ext4".into()),
            label: None,
            uuid: None,
            size_bytes: 1,
            mount_point: mount.map(PathBuf::from),
            other_mounts: Vec::new(),
            total_bytes: None,
            used_bytes: None,
        }
    }

    fn disk(partitions: Vec<Partition>) -> Disk {
        Disk {
            name: DiskName::parse("sda").unwrap(),
            model: None,
            serial: None,
            size_bytes: 1,
            transport: Transport::Usb,
            rotational: false,
            removable: false,
            partitions,
        }
    }

    #[test]
    fn root_disk_holds_data_dir() {
        let d = disk(vec![
            part("sda1", Some("/boot/firmware")),
            part("sda2", Some("/")),
        ]);
        assert!(d.holds_any(&["/var/lib/lar".into()]));
    }

    #[test]
    fn other_mounts_do_not_hold_data_dir() {
        let d = disk(vec![part("sda1", Some("/DATA/Volumes/x")), part("sda2", None)]);
        assert!(!d.holds_any(&["/".into(), "/var/lib/lar".into(), "/DATA".into()]));
    }

    #[test]
    fn stacked_or_extra_mounts_hold_the_system() {
        let mut lvm = part("sda2", None);
        lvm.other_mounts = vec!["/".into()];
        assert!(disk(vec![part("sda1", None), lvm]).holds_any(&["/var/lib/lar".into()]));
    }

    #[test]
    fn mounted_in_compares_the_parent_only() {
        let p = part("sda1", Some("/DATA/Volumes/x"));
        assert!(p.is_mounted_in(Path::new("/DATA/Volumes")));
        assert!(!part("sda1", Some("/DATA/Volumes/x/y")).is_mounted_in(Path::new("/DATA/Volumes")));
        assert!(!part("sda1", None).is_mounted_in(Path::new("/DATA/Volumes")));
    }
}
