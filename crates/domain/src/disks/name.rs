use std::fmt;

use crate::DomainError;

/// Kernel name of a disk or partition (`sda`, `nvme0n1p2`, `mmcblk0`).
///
/// Only lowercase letters and digits, so it can never carry a path or an
/// option into `/dev/<name>` or a command line.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DiskName(String);

const MAX_LEN: usize = 32;

impl DiskName {
    pub fn parse(s: &str) -> Result<Self, DomainError> {
        let ok = !s.is_empty()
            && s.len() <= MAX_LEN
            && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
        if ok {
            Ok(Self(s.to_owned()))
        } else {
            Err(DomainError::Invalid(
                "disk names are lowercase letters and digits only".into(),
            ))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DiskName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_kernel_names() {
        for n in ["sda", "sda1", "nvme0n1p2", "mmcblk0p1"] {
            assert_eq!(DiskName::parse(n).unwrap().as_str(), n);
        }
    }

    #[test]
    fn rejects_anything_else() {
        for n in [
            "",
            "../sda",
            "sda/1",
            "SDA",
            "dm-0",
            "sda 1",
            "-o",
            &"a".repeat(33),
        ] {
            assert!(DiskName::parse(n).is_err(), "{n}");
        }
    }
}
