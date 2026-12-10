//! Copying and duplicating: picks a free "copy" name, then hands the work to the copier.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{Entry, EntryKind, FileCopier, FileName, FileStore, RelativePath, free_copy_name};

/// Use case: copy an item into a folder. When the folder already has that name the copy
/// gets "name copy", "name copy 2"...; copying into the item's own folder is a duplicate.
#[derive(Clone)]
pub struct CopyEntry {
    store: Arc<dyn FileStore>,
    copier: Arc<dyn FileCopier>,
}

impl std::fmt::Debug for CopyEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CopyEntry").finish_non_exhaustive()
    }
}

impl CopyEntry {
    pub fn new(store: Arc<dyn FileStore>, copier: Arc<dyn FileCopier>) -> Self {
        Self { store, copier }
    }

    // shortcut: the copy runs inside the request; a very large folder keeps it open until done.
    pub async fn execute(&self, from: &RelativePath, to_dir: &RelativePath) -> Result<Entry, DomainError> {
        let (Some(parent), Some(name)) = (from.parent(), from.name()) else {
            return Err(DomainError::Invalid("the files root cannot be copied".into()));
        };
        if is_inside(to_dir, from) {
            return Err(DomainError::Invalid(
                "a folder cannot be copied into itself".into(),
            ));
        }
        let source = self
            .store
            .list(&parent)
            .await?
            .into_iter()
            .find(|e| e.path == *from);
        let source = source.ok_or_else(|| DomainError::NotFound(from.to_string()))?;
        let siblings = self.store.list(to_dir).await?;
        let is_dir = source.kind == EntryKind::Dir;
        let free = free_copy_name(name, is_dir, |n| siblings.iter().any(|e| e.name == n))
            .ok_or_else(|| DomainError::Conflict(format!("too many copies of {name}")))?;
        let to = to_dir.child(&FileName::parse(&free)?);
        self.copier.copy(from, &to).await
    }
}

/// True when `dir` is `item` or below it.
fn is_inside(dir: &RelativePath, item: &RelativePath) -> bool {
    dir == item || dir.as_str().starts_with(&format!("{item}/"))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::super::fake::{Fake, entry};
    use super::*;

    #[derive(Default)]
    struct Copies(Mutex<Vec<String>>);

    #[async_trait]
    impl FileCopier for Copies {
        async fn copy(&self, from: &RelativePath, to: &RelativePath) -> Result<Entry, DomainError> {
            self.0.lock().unwrap().push(format!("{from} -> {to}"));
            Ok(entry(to.as_str(), EntryKind::File))
        }
    }

    async fn copy(
        listing: Vec<Entry>,
        from: &str,
        to_dir: &str,
    ) -> (Result<Entry, DomainError>, Vec<String>) {
        let copies = Arc::new(Copies::default());
        let use_case = CopyEntry::new(
            Arc::new(Fake {
                listing,
                ..Fake::default()
            }),
            copies.clone(),
        );
        let p = |s: &str| RelativePath::parse(s).unwrap();
        let result = use_case.execute(&p(from), &p(to_dir)).await;
        let done = copies.0.lock().unwrap().clone();
        (result, done)
    }

    #[tokio::test]
    async fn duplicates_next_to_the_original() {
        let listing = vec![
            entry("Docs/a.txt", EntryKind::File),
            entry("Docs/a copy.txt", EntryKind::File),
        ];
        let (result, done) = copy(listing, "Docs/a.txt", "Docs").await;
        assert!(result.is_ok());
        assert_eq!(done, ["Docs/a.txt -> Docs/a copy 2.txt"]);
    }

    #[tokio::test]
    async fn folders_keep_their_dots() {
        let (_, done) = copy(vec![entry("v1.2", EntryKind::Dir)], "v1.2", "").await;
        assert_eq!(done, ["v1.2 -> v1.2 copy"]);
    }

    #[tokio::test]
    async fn refuses_root_self_and_missing() {
        let dir = vec![entry("A", EntryKind::Dir)];
        assert!(matches!(
            copy(dir.clone(), "", "A").await.0,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            copy(dir.clone(), "A", "A/B").await.0,
            Err(DomainError::Invalid(_))
        ));
        assert!(copy(dir.clone(), "A", "AB").await.0.is_ok());
        assert!(matches!(
            copy(dir, "Z", "").await.0,
            Err(DomainError::NotFound(_))
        ));
    }
}
