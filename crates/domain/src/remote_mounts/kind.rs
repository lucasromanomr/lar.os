use std::fmt;

use crate::DomainError;

/// The two network filesystems the LarOS mounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShareKind {
    /// Windows / Samba shares (`mount -t cifs`).
    Smb,
    /// NFS exports (`mount -t nfs`).
    Nfs,
}

impl ShareKind {
    /// The name the API uses: `smb` or `nfs`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Smb => "smb",
            Self::Nfs => "nfs",
        }
    }

    /// Parses `smb` or `nfs`.
    pub fn parse(s: &str) -> Result<Self, DomainError> {
        match s {
            "smb" => Ok(Self::Smb),
            "nfs" => Ok(Self::Nfs),
            _ => Err(DomainError::Invalid("kind must be smb or nfs".into())),
        }
    }

    /// The filesystem type given to `mount -t`.
    pub fn fs_type(self) -> &'static str {
        match self {
            Self::Smb => "cifs",
            Self::Nfs => "nfs",
        }
    }

    /// The mount helper program that must be installed.
    pub fn helper(self) -> &'static str {
        match self {
            Self::Smb => "mount.cifs",
            Self::Nfs => "mount.nfs",
        }
    }

    /// The Debian / Raspberry Pi OS package that ships [`Self::helper`].
    pub fn helper_package(self) -> &'static str {
        match self {
            Self::Smb => "cifs-utils",
            Self::Nfs => "nfs-common",
        }
    }

    /// Whether a `/proc/self/mountinfo` filesystem type belongs to this kind.
    pub fn matches_fs_type(self, fs_type: &str) -> bool {
        match self {
            Self::Smb => matches!(fs_type, "cifs" | "smb3"),
            Self::Nfs => matches!(fs_type, "nfs" | "nfs4"),
        }
    }
}

impl fmt::Display for ShareKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// SMB protocol dialects `mount.cifs` accepts as `vers=`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmbVersion {
    V1,
    V2,
    V2_1,
    V3,
    V3_0,
    V3_1_1,
}

impl SmbVersion {
    /// Parses one of `1.0`, `2.0`, `2.1`, `3` (newest 3.x), `3.0`, `3.1.1`.
    pub fn parse(s: &str) -> Result<Self, DomainError> {
        Ok(match s {
            "1.0" => Self::V1,
            "2.0" => Self::V2,
            "2.1" => Self::V2_1,
            "3" => Self::V3,
            "3.0" => Self::V3_0,
            "3.1.1" => Self::V3_1_1,
            _ => {
                return Err(DomainError::Invalid(
                    "SMB version must be one of 1.0, 2.0, 2.1, 3, 3.0, 3.1.1".into(),
                ));
            }
        })
    }

    /// The value of the `vers=` option.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::V1 => "1.0",
            Self::V2 => "2.0",
            Self::V2_1 => "2.1",
            Self::V3 => "3",
            Self::V3_0 => "3.0",
            Self::V3_1_1 => "3.1.1",
        }
    }
}

/// NFS protocol versions `mount.nfs` accepts as `vers=`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NfsVersion {
    V3,
    V4,
    V4_0,
    V4_1,
    V4_2,
}

impl NfsVersion {
    /// Parses one of `3`, `4`, `4.0`, `4.1`, `4.2`.
    pub fn parse(s: &str) -> Result<Self, DomainError> {
        Ok(match s {
            "3" => Self::V3,
            "4" => Self::V4,
            "4.0" => Self::V4_0,
            "4.1" => Self::V4_1,
            "4.2" => Self::V4_2,
            _ => {
                return Err(DomainError::Invalid(
                    "NFS version must be one of 3, 4, 4.0, 4.1, 4.2".into(),
                ));
            }
        })
    }

    /// The value of the `vers=` option.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::V3 => "3",
            Self::V4 => "4",
            Self::V4_0 => "4.0",
            Self::V4_1 => "4.1",
            Self::V4_2 => "4.2",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_round_trip_and_reject_anything_else() {
        for v in ["1.0", "2.0", "2.1", "3", "3.0", "3.1.1"] {
            assert_eq!(SmbVersion::parse(v).unwrap().as_str(), v);
        }
        for v in ["3", "4", "4.0", "4.1", "4.2"] {
            assert_eq!(NfsVersion::parse(v).unwrap().as_str(), v);
        }
        for v in ["", "4,ro", "3.0,sec=none", "default", "4.2 "] {
            assert!(SmbVersion::parse(v).is_err(), "{v}");
            assert!(NfsVersion::parse(v).is_err(), "{v}");
        }
    }

    #[test]
    fn kinds() {
        assert_eq!(ShareKind::parse("smb").unwrap(), ShareKind::Smb);
        assert!(ShareKind::parse("cifs").is_err());
        assert!(ShareKind::Smb.matches_fs_type("smb3"));
        assert!(ShareKind::Nfs.matches_fs_type("nfs4"));
        assert!(!ShareKind::Nfs.matches_fs_type("ext4"));
    }
}
