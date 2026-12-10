//! "Compress": packs items of one folder into a new zip next to them.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{Archiver, Entry, FileName, FileStore, RelativePath, archive_name, free_copy_name};

/// More would make the request body and the zip listing unreasonable for a Pi.
const MAX_ITEMS: usize = 1_000;

/// Use case: zip one or more siblings into "<name>.zip" or "Archive.zip" in their folder.
#[derive(Clone)]
pub struct CompressEntries {
    store: Arc<dyn FileStore>,
    archiver: Arc<dyn Archiver>,
}

impl std::fmt::Debug for CompressEntries {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CompressEntries").finish_non_exhaustive()
    }
}

impl CompressEntries {
    pub fn new(store: Arc<dyn FileStore>, archiver: Arc<dyn Archiver>) -> Self {
        Self { store, archiver }
    }

    // shortcut: compressing runs inside the request; a very large folder keeps it open until done.
    pub async fn execute(&self, items: &[RelativePath]) -> Result<Entry, DomainError> {
        let (dir, names) = siblings(items)?;
        let taken = self.store.list(&dir).await?;
        let wanted = archive_name(&names);
        let free = free_copy_name(&wanted, false, |n| taken.iter().any(|e| e.name == n))
            .ok_or_else(|| DomainError::Conflict(format!("too many copies of {wanted}")))?;
        self.archiver
            .compress(items, &dir.child(&FileName::parse(&free)?))
            .await
    }
}

/// The folder the items share and their names. Refuses none, too many, the root,
/// repeats and items from different folders.
fn siblings(items: &[RelativePath]) -> Result<(RelativePath, Vec<&str>), DomainError> {
    if items.is_empty() || items.len() > MAX_ITEMS {
        return Err(DomainError::Invalid(format!(
            "compress takes 1 to {MAX_ITEMS} items"
        )));
    }
    let mut dir = None;
    let mut names = Vec::with_capacity(items.len());
    for item in items {
        let (Some(parent), Some(name)) = (item.parent(), item.name()) else {
            return Err(DomainError::Invalid("the files root cannot be compressed".into()));
        };
        if dir.get_or_insert_with(|| parent.clone()) != &parent {
            return Err(DomainError::Invalid(
                "compressed items must share one folder".into(),
            ));
        }
        if names.contains(&name) {
            return Err(DomainError::Invalid(format!("{item} is listed twice")));
        }
        names.push(name);
    }
    Ok((dir.unwrap_or_default(), names))
}

#[cfg(test)]
mod tests {
    use super::super::fake::{Fake, FakeArchiver, entry};
    use super::*;
    use lar_domain::files::EntryKind;

    fn paths(raw: &[&str]) -> Vec<RelativePath> {
        raw.iter().map(|p| RelativePath::parse(p).unwrap()).collect()
    }

    async fn compress(listing: Vec<Entry>, items: &[&str]) -> (Result<Entry, DomainError>, Vec<String>) {
        let archiver = Arc::new(FakeArchiver::default());
        let store = Arc::new(Fake {
            listing,
            ..Fake::default()
        });
        let result = CompressEntries::new(store, archiver.clone())
            .execute(&paths(items))
            .await;
        (result, archiver.calls())
    }

    #[tokio::test]
    async fn names_the_zip_after_one_item_or_archive() {
        let (_, calls) = compress(vec![entry("D/Trip.zip", EntryKind::File)], &["D/Trip"]).await;
        assert_eq!(calls, ["compress D/Trip -> D/Trip copy.zip"]);
        let (_, calls) = compress(Vec::new(), &["a", "b"]).await;
        assert_eq!(calls, ["compress a,b -> Archive.zip"]);
    }

    #[tokio::test]
    async fn refuses_bad_selections() {
        for items in [&[][..], &[""], &["a/x", "b/y"], &["a", "a"]] {
            let (result, calls) = compress(Vec::new(), items).await;
            assert!(matches!(result, Err(DomainError::Invalid(_))), "{items:?}");
            assert!(calls.is_empty());
        }
    }
}
