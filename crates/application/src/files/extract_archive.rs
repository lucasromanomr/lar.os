//! "Extract": unpacks an archive into a new folder next to it.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{ArchiveKind, Archiver, Entry, FileName, FileStore, RelativePath, free_copy_name};

/// Use case: unpack "Trip.zip" into the folder "Trip" (or "Trip copy" when taken).
#[derive(Clone)]
pub struct ExtractArchive {
    store: Arc<dyn FileStore>,
    archiver: Arc<dyn Archiver>,
}

impl std::fmt::Debug for ExtractArchive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExtractArchive").finish_non_exhaustive()
    }
}

impl ExtractArchive {
    pub fn new(store: Arc<dyn FileStore>, archiver: Arc<dyn Archiver>) -> Self {
        Self { store, archiver }
    }

    // shortcut: extracting runs inside the request; a very large archive keeps it open until done.
    pub async fn execute(&self, archive: &RelativePath) -> Result<Entry, DomainError> {
        let (Some(dir), Some(name)) = (archive.parent(), archive.name()) else {
            return Err(DomainError::Invalid("the files root is not an archive".into()));
        };
        let (stem, kind) = ArchiveKind::from_name(name)
            .ok_or_else(|| DomainError::Invalid(format!("{name} is not a .zip, .tar or .tar.gz file")))?;
        let taken = self.store.list(&dir).await?;
        let free = free_copy_name(stem, true, |n| taken.iter().any(|e| e.name == n))
            .ok_or_else(|| DomainError::Conflict(format!("too many copies of {stem}")))?;
        self.archiver
            .extract(archive, kind, &dir.child(&FileName::parse(&free)?))
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::{Fake, FakeArchiver, entry};
    use super::*;
    use lar_domain::files::EntryKind;

    async fn extract(listing: Vec<Entry>, archive: &str) -> (Result<Entry, DomainError>, Vec<String>) {
        let archiver = Arc::new(FakeArchiver::default());
        let store = Arc::new(Fake {
            listing,
            ..Fake::default()
        });
        let path = RelativePath::parse(archive).unwrap();
        let result = ExtractArchive::new(store, archiver.clone()).execute(&path).await;
        (result, archiver.calls())
    }

    #[tokio::test]
    async fn unpacks_next_to_the_archive_under_a_free_name() {
        let listing = vec![
            entry("D/Trip.2024.tar.gz", EntryKind::File),
            entry("D/Trip.2024", EntryKind::Dir),
        ];
        let (result, calls) = extract(listing, "D/Trip.2024.tar.gz").await;
        assert!(result.is_ok());
        assert_eq!(calls, ["extract D/Trip.2024.tar.gz TarGz -> D/Trip.2024 copy"]);
    }

    #[tokio::test]
    async fn refuses_other_files_and_the_root() {
        for path in ["notes.txt", ""] {
            let (result, calls) = extract(Vec::new(), path).await;
            assert!(matches!(result, Err(DomainError::Invalid(_))));
            assert!(calls.is_empty());
        }
    }
}
