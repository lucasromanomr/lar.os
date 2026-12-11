//! Reads one folder of the files root for the index: its stamp and its visible items.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{FileName, FolderScanner, RelativePath, ScannedFolder};

use crate::files::jail::{Jail, entry_from};

/// File-system magic numbers (`statfs`) of network and FUSE mounts: SMB/CIFS, NFS and FUSE
/// (rclone cloud drives). Walking them would be slow, wake remote servers or cost API calls.
const REMOTE_FILESYSTEMS: [i128; 4] = [0xFF53_4D42, 0xFE53_4D42, 0x6969, 0x6573_5546];

/// Reads folders below the root without following links, skipping hidden names.
#[derive(Debug, Clone)]
pub struct LocalFolderScanner {
    jail: Jail,
}

impl LocalFolderScanner {
    /// Creates `root` if missing. Blocking: call at start-up.
    pub fn open(root: &Path) -> Result<Self, DomainError> {
        Ok(Self {
            jail: Jail::open(root)?,
        })
    }
}

/// The folder's modification time in nanoseconds, or `None` on a remote file system.
fn stamp_of(real: &Path) -> std::io::Result<Option<i64>> {
    let meta = std::fs::symlink_metadata(real)?;
    let remote = rustix::fs::statfs(real).is_ok_and(|fs| REMOTE_FILESYSTEMS.contains(&i128::from(fs.f_type)));
    Ok((!remote).then(|| {
        meta.mtime()
            .saturating_mul(1_000_000_000)
            .saturating_add(meta.mtime_nsec())
    }))
}

fn read(real: &Path, dir: &RelativePath) -> std::io::Result<ScannedFolder> {
    let stamp = stamp_of(real)?.unwrap_or(0);
    let mut entries = Vec::new();
    for child in std::fs::read_dir(real)?.flatten() {
        let Some(name) = child.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let (Ok(file_name), Ok(meta)) = (FileName::parse(&name), std::fs::symlink_metadata(child.path()))
        else {
            continue;
        };
        entries.push(entry_from(dir.child(&file_name), &meta));
    }
    Ok(ScannedFolder { stamp, entries })
}

impl LocalFolderScanner {
    /// The folder's real path, or `None` when it is gone or not a folder any more.
    async fn real(&self, dir: &RelativePath) -> Result<Option<PathBuf>, DomainError> {
        match self.jail.real_dir(dir).await {
            Ok(real) => Ok(Some(real)),
            Err(DomainError::NotFound(_) | DomainError::Invalid(_)) => Ok(None),
            Err(e) => Err(e),
        }
    }
}

#[async_trait]
impl FolderScanner for LocalFolderScanner {
    async fn stamp(&self, dir: &RelativePath) -> Result<Option<i64>, DomainError> {
        let Some(real) = self.real(dir).await? else {
            return Ok(None);
        };
        tokio::task::spawn_blocking(move || stamp_of(&real))
            .await
            .map_err(|e| DomainError::external("file index", e))?
            .map_err(|e| DomainError::external("file index", e))
    }

    async fn scan(&self, dir: &RelativePath) -> Result<ScannedFolder, DomainError> {
        let real = self
            .real(dir)
            .await?
            .ok_or_else(|| DomainError::NotFound(dir.to_string()))?;
        let owned = dir.clone();
        tokio::task::spawn_blocking(move || read(&real, &owned))
            .await
            .map_err(|e| DomainError::external("file index", e))?
            .map_err(|e| DomainError::external("file index", e))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[tokio::test]
    async fn lists_visible_items_and_says_when_a_folder_is_gone() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("Docs/Sub")).unwrap();
        fs::write(tmp.path().join("Docs/a.txt"), "x").unwrap();
        fs::write(tmp.path().join("Docs/.hidden"), "x").unwrap();
        let scanner = LocalFolderScanner::open(tmp.path()).unwrap();
        let docs = RelativePath::parse("Docs").unwrap();
        let stamp = scanner.stamp(&docs).await.unwrap();
        assert!(stamp.is_some_and(|s| s > 0));
        let mut names: Vec<String> = scanner
            .scan(&docs)
            .await
            .unwrap()
            .entries
            .into_iter()
            .map(|e| e.path.to_string())
            .collect();
        names.sort();
        assert_eq!(names, ["Docs/Sub", "Docs/a.txt"]);
        assert_eq!(
            scanner
                .stamp(&RelativePath::parse("Nope").unwrap())
                .await
                .unwrap(),
            None
        );
        assert_eq!(
            scanner
                .stamp(&RelativePath::parse("Docs/a.txt").unwrap())
                .await
                .unwrap(),
            None
        );
    }
}
