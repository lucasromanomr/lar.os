use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{EntryKind, FileIndexStore, FolderScanner, RelativePath};

/// Use case: one step of the index pass. Brings one folder's items up to date and says which
/// sub-folders to visit next. An unchanged folder (same stamp) is not read again unless the
/// pass is `full`, which also catches files edited in place (their folder's stamp stays put).
#[derive(Clone)]
pub struct IndexFolder {
    store: Arc<dyn FileIndexStore>,
    scanner: Arc<dyn FolderScanner>,
}

impl std::fmt::Debug for IndexFolder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IndexFolder").finish_non_exhaustive()
    }
}

/// What one step did, for the pass's pacing: reading a folder costs far more than a stamp.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct FolderStep {
    /// Sub-folders to visit next (real folders only; links are never followed).
    pub children: Vec<RelativePath>,
    /// The folder was read from the disk.
    pub read: bool,
}

impl IndexFolder {
    pub fn new(store: Arc<dyn FileIndexStore>, scanner: Arc<dyn FolderScanner>) -> Self {
        Self { store, scanner }
    }

    pub async fn execute(&self, dir: &RelativePath, full: bool) -> Result<FolderStep, DomainError> {
        let Some(stamp) = self.scanner.stamp(dir).await? else {
            self.store.remove_folder(dir).await?;
            return Ok(FolderStep::default());
        };
        if !full && self.store.folder_stamp(dir).await? == Some(stamp) {
            let children = self.store.child_folders(dir).await?;
            return Ok(FolderStep {
                children,
                read: false,
            });
        }
        let folder = self.scanner.scan(dir).await?;
        self.store.replace_folder(dir, &folder).await?;
        let children = folder
            .entries
            .iter()
            .filter(|e| e.kind == EntryKind::Dir)
            .map(|e| e.path.clone())
            .collect();
        Ok(FolderStep { children, read: true })
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::files::ScannedFolder;

    use super::*;
    use crate::files::fake::entry;
    use crate::files::fake_index::{FakeScanner, MemoryIndex};

    fn path(raw: &str) -> RelativePath {
        RelativePath::parse(raw).unwrap()
    }

    fn disk(stamp: i64) -> FakeScanner {
        let mut scanner = FakeScanner::default();
        let root = ScannedFolder {
            stamp,
            entries: vec![entry("Docs", EntryKind::Dir), entry("a.txt", EntryKind::File)],
        };
        scanner.folders.insert(String::new(), Some(root));
        scanner
    }

    #[tokio::test]
    async fn reads_a_new_or_changed_folder_and_skips_an_unchanged_one() {
        let store = Arc::new(MemoryIndex::new(true, false));
        let scanner = Arc::new(disk(1));
        let index = IndexFolder::new(store.clone(), scanner.clone());
        let first = index.execute(&path(""), false).await.unwrap();
        assert_eq!(
            first,
            FolderStep {
                children: vec![path("Docs")],
                read: true
            }
        );
        let again = index.execute(&path(""), false).await.unwrap();
        assert_eq!(
            again,
            FolderStep {
                children: vec![path("Docs")],
                read: false
            }
        );
        assert_eq!(scanner.scans.lock().unwrap().len(), 1);
        let full = index.execute(&path(""), true).await.unwrap();
        assert!(full.read);
    }

    #[tokio::test]
    async fn forgets_a_folder_that_is_gone_or_not_indexable() {
        let store = Arc::new(MemoryIndex::new(true, false));
        let index = IndexFolder::new(store.clone(), Arc::new(disk(1)));
        index.execute(&path(""), false).await.unwrap();
        let gone = Arc::new(FakeScanner::default());
        let step = IndexFolder::new(store.clone(), gone)
            .execute(&path(""), false)
            .await
            .unwrap();
        assert_eq!(step, FolderStep::default());
        assert!(store.paths().is_empty());
    }
}
