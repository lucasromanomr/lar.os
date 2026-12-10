//! Reads the live mount table from `/proc/self/mountinfo`.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::remote_mounts::{MountTable, ShareKind};

/// One line of `mountinfo`: where something is mounted and its type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MountEntry {
    pub mount_point: PathBuf,
    pub fs_type: String,
}

/// Parses `mountinfo` (see proc(5)): field 5 is the mount point, and the
/// filesystem type follows the lone `-` that ends the optional fields.
/// Malformed lines are skipped.
pub(crate) fn parse_mountinfo(text: &[u8]) -> Vec<MountEntry> {
    text.split(|b| *b == b'\n')
        .filter_map(|line| {
            let fields: Vec<&[u8]> = line.split(|b| *b == b' ').collect();
            let mount_point = fields.get(4)?;
            let dash = fields.iter().skip(6).position(|f| *f == b"-")? + 6;
            let fs_type = fields.get(dash + 1)?;
            Some(MountEntry {
                mount_point: PathBuf::from(OsString::from_vec(unescape(mount_point))),
                fs_type: String::from_utf8_lossy(fs_type).into_owned(),
            })
        })
        .collect()
}

/// The kernel writes space, tab, newline and backslash in paths as `\ooo`
/// octal escapes (`\040` for a space).
fn unescape(field: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(field.len());
    let mut i = 0;
    while i < field.len() {
        let octal = field
            .get(i + 1..i + 4)
            .filter(|d| field[i] == b'\\' && d.iter().all(|c| (b'0'..=b'7').contains(c)));
        match octal.map(|d| d.iter().fold(0u32, |n, c| n * 8 + u32::from(c - b'0'))) {
            Some(n) if n <= 0xff => {
                out.push(n as u8);
                i += 4;
            }
            _ => {
                out.push(field[i]);
                i += 1;
            }
        }
    }
    out
}

/// [`MountTable`] backed by a `mountinfo` file.
#[derive(Debug, Clone)]
pub struct ProcMountTable {
    path: PathBuf,
}

impl Default for ProcMountTable {
    fn default() -> Self {
        Self::new("/proc/self/mountinfo".into())
    }
}

impl ProcMountTable {
    /// Reads `path` instead of `/proc/self/mountinfo` (for tests).
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Every entry of the table.
    pub(crate) async fn entries(&self) -> Result<Vec<MountEntry>, DomainError> {
        let text = tokio::fs::read(&self.path).await.map_err(|e| DomainError::Read {
            what: "mount table",
            reason: e.to_string(),
        })?;
        Ok(parse_mountinfo(&text))
    }

    /// Whether anything at all is mounted at `at`.
    pub(crate) async fn is_mount_point(&self, at: &Path) -> Result<bool, DomainError> {
        Ok(self.entries().await?.iter().any(|e| e.mount_point == at))
    }
}

#[async_trait]
impl MountTable for ProcMountTable {
    async fn mounted(&self, kind: ShareKind) -> Result<Vec<PathBuf>, DomainError> {
        Ok(self
            .entries()
            .await?
            .into_iter()
            .filter(|e| kind.matches_fs_type(&e.fs_type))
            .map(|e| e.mount_point)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = "\
22 1 179:2 / / rw,relatime shared:1 - ext4 /dev/mmcblk0p2 rw
40 22 0:38 / /DATA/Volumes/Family\\040NAS rw,nosuid,nodev,noexec,relatime shared:80 - cifs //nas.local/Photos rw,vers=3.1.1,soft
41 22 0:39 / /DATA/Volumes/Backup rw,nosuid,nodev,noexec,relatime shared:81 master:2 - nfs4 192.168.1.20:/srv rw,vers=4.2,soft
42 22 8:1 / /DATA/Volumes/Tab\\011and\\134slash rw - exfat /dev/sda1 rw
broken line
43 22 0:40 / /mnt/x rw
";

    #[test]
    fn parses_mount_points_and_types() {
        let entries = parse_mountinfo(FIXTURE.as_bytes());
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[1].mount_point, PathBuf::from("/DATA/Volumes/Family NAS"));
        assert_eq!(entries[1].fs_type, "cifs");
        assert_eq!(entries[2].fs_type, "nfs4");
        assert_eq!(
            entries[3].mount_point,
            PathBuf::from("/DATA/Volumes/Tab\tand\\slash")
        );
    }

    #[test]
    fn leaves_odd_escapes_alone() {
        assert_eq!(unescape(b"a\\9b\\04"), b"a\\9b\\04");
        assert_eq!(unescape(b"\\777"), b"\\777");
    }

    #[tokio::test]
    async fn filters_by_kind() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("mountinfo");
        std::fs::write(&path, FIXTURE).unwrap();
        let table = ProcMountTable::new(path);
        assert_eq!(
            table.mounted(ShareKind::Smb).await.unwrap(),
            [PathBuf::from("/DATA/Volumes/Family NAS")]
        );
        assert_eq!(
            table.mounted(ShareKind::Nfs).await.unwrap(),
            [PathBuf::from("/DATA/Volumes/Backup")]
        );
        assert!(table.is_mount_point(Path::new("/")).await.unwrap());
    }

    #[tokio::test]
    async fn reads_the_real_table() {
        let entries = ProcMountTable::default().entries().await.unwrap();
        assert!(entries.iter().any(|e| e.mount_point == Path::new("/")));
    }
}
