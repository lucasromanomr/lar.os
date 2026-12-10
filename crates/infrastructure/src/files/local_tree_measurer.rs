//! "Get Info" numbers for items in the files root on the local disk.

use std::io;
use std::path::Path;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{RelativePath, TreeInfo, TreeMeasurer};

use super::jail::{Jail, io_error};

// shortcut: stops after 200k items so one huge folder cannot keep a Pi busy; the result says so.
const MAX_ITEMS: u64 = 200_000;

/// Walks a folder tree without following links.
#[derive(Debug, Clone)]
pub struct LocalTreeMeasurer {
    jail: Jail,
}

impl LocalTreeMeasurer {
    /// Creates `root` if missing. Blocking: call at start-up.
    pub fn open(root: &Path) -> Result<Self, DomainError> {
        Ok(Self {
            jail: Jail::open(root)?,
        })
    }
}

#[async_trait]
impl TreeMeasurer for LocalTreeMeasurer {
    async fn measure(&self, path: &RelativePath) -> Result<TreeInfo, DomainError> {
        let location = self.jail.location(path).await?;
        let walked = tokio::task::spawn_blocking(move || {
            let mut info = TreeInfo::default();
            walk(&location, &mut info, true).map(|()| info)
        })
        .await
        .map_err(|e| DomainError::external("files info", e))?;
        walked.map_err(|e| io_error(e, path))
    }
}

/// Adds `path` (and, for a folder, everything below it) to `info`. The top item itself
/// is not counted as a folder. Unreadable children are skipped, not fatal.
fn walk(path: &Path, info: &mut TreeInfo, top: bool) -> io::Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
    if !meta.is_dir() {
        info.files += 1;
        info.bytes += meta.len();
        return Ok(());
    }
    if !top {
        info.folders += 1;
    }
    let children = match std::fs::read_dir(path) {
        Ok(children) => children,
        Err(e) if top => return Err(e),
        Err(_) => return Ok(()),
    };
    for child in children.flatten() {
        if info.files + info.folders >= MAX_ITEMS {
            info.truncated = true;
            return Ok(());
        }
        let _ = walk(&child.path(), info, false);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[tokio::test]
    async fn counts_files_folders_and_bytes() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("A/b/c")).unwrap();
        fs::write(tmp.path().join("A/one"), "12345").unwrap();
        fs::write(tmp.path().join("A/b/two"), "123").unwrap();
        std::os::unix::fs::symlink("/etc", tmp.path().join("A/link")).unwrap();
        let measurer = LocalTreeMeasurer::open(tmp.path()).unwrap();

        let info = measurer
            .measure(&RelativePath::parse("A").unwrap())
            .await
            .unwrap();
        assert_eq!((info.files, info.folders, info.truncated), (3, 2, false));
        assert_eq!(info.bytes, 5 + 3 + "/etc".len() as u64);

        let file = measurer
            .measure(&RelativePath::parse("A/one").unwrap())
            .await
            .unwrap();
        assert_eq!((file.files, file.folders, file.bytes), (1, 0, 5));
        let missing = measurer.measure(&RelativePath::parse("nope").unwrap()).await;
        assert!(matches!(missing, Err(DomainError::NotFound(_))));
    }
}
