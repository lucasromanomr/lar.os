use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{Entry, EntryKind, FileStore, RelativePath};

/// Use case: show a folder, folders first, then by name ignoring case.
#[derive(Clone)]
pub struct ListDirectory {
    store: Arc<dyn FileStore>,
}

impl std::fmt::Debug for ListDirectory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListDirectory").finish_non_exhaustive()
    }
}

impl ListDirectory {
    pub fn new(store: Arc<dyn FileStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, dir: &RelativePath) -> Result<Vec<Entry>, DomainError> {
        let mut entries = self.store.list(dir).await?;
        entries.sort_by_cached_key(|e| (e.kind != EntryKind::Dir, e.name.to_lowercase()));
        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::{Fake, entry};
    use super::*;

    #[tokio::test]
    async fn folders_first_then_name_ignoring_case() {
        let fake = Fake {
            listing: vec![
                entry("b.txt", EntryKind::File),
                entry("Zeta", EntryKind::Dir),
                entry("A.txt", EntryKind::File),
                entry("link", EntryKind::Symlink),
                entry("alpha", EntryKind::Dir),
            ],
            ..Fake::default()
        };
        let names: Vec<_> = ListDirectory::new(Arc::new(fake))
            .execute(&RelativePath::root())
            .await
            .unwrap()
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(names, ["alpha", "Zeta", "A.txt", "b.txt", "link"]);
    }
}
