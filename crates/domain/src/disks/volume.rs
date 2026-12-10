use std::fmt;

use super::DiskName;

/// Filesystems the LarOS mounts. Anything else (swap, LUKS, LVM) stays unmounted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filesystem {
    Ext2,
    Ext3,
    Ext4,
    Btrfs,
    Xfs,
    F2fs,
    Vfat,
    Exfat,
    Ntfs,
    Ntfs3,
    Hfsplus,
}

impl Filesystem {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "ext2" => Self::Ext2,
            "ext3" => Self::Ext3,
            "ext4" => Self::Ext4,
            "btrfs" => Self::Btrfs,
            "xfs" => Self::Xfs,
            "f2fs" => Self::F2fs,
            "vfat" => Self::Vfat,
            "exfat" => Self::Exfat,
            "ntfs" => Self::Ntfs,
            "ntfs3" => Self::Ntfs3,
            "hfsplus" => Self::Hfsplus,
            _ => return None,
        })
    }

    /// The name `mount -t` expects.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ext2 => "ext2",
            Self::Ext3 => "ext3",
            Self::Ext4 => "ext4",
            Self::Btrfs => "btrfs",
            Self::Xfs => "xfs",
            Self::F2fs => "f2fs",
            Self::Vfat => "vfat",
            Self::Exfat => "exfat",
            Self::Ntfs => "ntfs",
            Self::Ntfs3 => "ntfs3",
            Self::Hfsplus => "hfsplus",
        }
    }
}

/// One safe path component for a mount directory under `Volumes/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VolumeName(String);

const MAX_CHARS: usize = 64;

impl VolumeName {
    /// From the filesystem label, falling back to the partition name when the
    /// label is missing or nothing usable is left after cleaning.
    pub fn from_label(label: Option<&str>, partition: &DiskName) -> Self {
        let cleaned: String = label
            .unwrap_or_default()
            .chars()
            .map(|c| {
                if c == '/' || c == '\\' || c.is_control() {
                    '_'
                } else {
                    c
                }
            })
            .take(MAX_CHARS)
            .collect();
        let cleaned = cleaned.trim().trim_start_matches('.').trim();
        if cleaned.is_empty() {
            Self(partition.as_str().to_owned())
        } else {
            Self(cleaned.to_owned())
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for VolumeName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(label: Option<&str>) -> String {
        VolumeName::from_label(label, &DiskName::parse("sdb1").unwrap())
            .as_str()
            .to_owned()
    }

    #[test]
    fn keeps_a_plain_label() {
        assert_eq!(name(Some("Café Photos")), "Café Photos");
    }

    #[test]
    fn never_yields_a_path() {
        assert_eq!(name(Some("../etc")), "_etc");
        assert_eq!(name(Some("a/b\\c")), "a_b_c");
        assert_eq!(name(Some("..")), "sdb1");
        assert_eq!(name(Some(".")), "sdb1");
        assert_eq!(name(Some("  ")), "sdb1");
        assert_eq!(name(Some(".hidden")), "hidden");
        assert_eq!(name(Some("x\ny")), "x_y");
        assert_eq!(name(None), "sdb1");
    }

    #[test]
    fn caps_the_length() {
        assert_eq!(name(Some(&"é".repeat(100))).chars().count(), 64);
    }

    #[test]
    fn filesystem_allowlist() {
        assert_eq!(Filesystem::parse("exfat"), Some(Filesystem::Exfat));
        assert_eq!(Filesystem::parse("exfat").unwrap().as_str(), "exfat");
        for other in ["swap", "crypto_LUKS", "LVM2_member", "", "ext4,rw"] {
            assert_eq!(Filesystem::parse(other), None);
        }
    }

    #[test]
    fn every_allowed_filesystem_round_trips_to_its_mount_type() {
        let names = [
            "ext2", "ext3", "ext4", "btrfs", "xfs", "f2fs", "vfat", "exfat", "ntfs", "ntfs3", "hfsplus",
        ];
        for fs in names {
            assert_eq!(Filesystem::parse(fs).map(Filesystem::as_str), Some(fs));
        }
        assert_eq!(Filesystem::parse("EXT4"), None);
    }
}
