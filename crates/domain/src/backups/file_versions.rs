//! Eligibility of backup snapshots for restoring one file in Files.

use std::path::Path;
use std::time::SystemTime;

use async_trait::async_trait;

use super::{BackupRepo, Snapshot, SnapshotId, Subject};
use crate::DomainError;
use crate::files::RelativePath;

/// One regular file at a particular backup time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileVersion {
    /// Full identifier as listed by the repository.
    pub snapshot: SnapshotId,
    /// When this backup was made.
    pub time: SystemTime,
    /// Size of this file alone.
    pub size_bytes: u64,
}

impl Snapshot {
    /// Only Files and explicit file or folder items can be opened from Files.
    /// Require their recorded root to agree with their tag on this server.
    pub fn covers_file(&self, root: &Path, file: &RelativePath) -> bool {
        let expected = match &self.subject {
            Subject::Files => root.to_owned(),
            Subject::Folder(folder) if file.below(folder).is_some() => root.join(folder.as_str()),
            _ => return false,
        };
        !file.is_root() && matches!(self.paths.as_slice(), [only] if Path::new(only) == expected)
    }
}

/// Reads regular files from snapshots without extracting neighboring entries.
#[async_trait]
pub trait FileArchive: Send + Sync {
    /// List only copies that contain this exact path.
    async fn versions(&self, repo: &BackupRepo, path: &RelativePath)
    -> Result<Vec<FileVersion>, DomainError>;

    /// Validate this version again and publish a fresh copy without overwriting.
    async fn restore_file(
        &self,
        repo: &BackupRepo,
        snapshot: &SnapshotId,
        path: &RelativePath,
    ) -> Result<RelativePath, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_versions_require_the_tag_root_and_exact_folder_boundary() {
        let root = Path::new("/files");
        let path = RelativePath::parse("trip/bag.txt").unwrap();
        let mut snapshot = Snapshot {
            id: SnapshotId::parse("abcdef01").unwrap(),
            subject: Subject::Folder(RelativePath::parse("trip").unwrap()),
            paths: vec!["/files/trip".into()],
            time: SystemTime::UNIX_EPOCH,
            size_bytes: None,
        };
        assert!(snapshot.covers_file(root, &path));
        assert!(!snapshot.covers_file(root, &RelativePath::parse("trip2/bag.txt").unwrap()));
        snapshot.paths.push("/secret".into());
        assert!(!snapshot.covers_file(root, &path));
        snapshot.paths = vec!["/files".into()];
        assert!(!snapshot.covers_file(root, &path));
        snapshot.subject = Subject::System;
        assert!(!snapshot.covers_file(root, &path));
        snapshot.subject = Subject::Files;
        assert!(snapshot.covers_file(root, &path));
        assert!(!snapshot.covers_file(root, &RelativePath::root()));
    }
}
