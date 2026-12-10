use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{Entry, FileName, FileStore, RelativePath};

/// Use case: give an item a new name in the same folder.
#[derive(Clone)]
pub struct RenameEntry {
    store: Arc<dyn FileStore>,
}

impl std::fmt::Debug for RenameEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenameEntry").finish_non_exhaustive()
    }
}

impl RenameEntry {
    pub fn new(store: Arc<dyn FileStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, path: &RelativePath, new_name: &FileName) -> Result<Entry, DomainError> {
        if path.is_root() {
            return Err(DomainError::Invalid("the files root cannot be renamed".into()));
        }
        self.store.rename(path, new_name).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::Fake;
    use super::*;

    #[tokio::test]
    async fn refuses_the_root_without_touching_the_store() {
        let fake = Arc::new(Fake::default());
        let name = FileName::parse("x").unwrap();
        let err = RenameEntry::new(fake.clone())
            .execute(&RelativePath::root(), &name)
            .await;
        assert!(matches!(err, Err(DomainError::Invalid(_))));
        assert!(fake.calls().is_empty());
    }

    #[tokio::test]
    async fn renames_other_items() {
        let fake = Arc::new(Fake::default());
        let name = FileName::parse("b").unwrap();
        RenameEntry::new(fake.clone())
            .execute(&RelativePath::parse("dir/a").unwrap(), &name)
            .await
            .unwrap();
        assert_eq!(fake.calls(), ["rename dir/a b"]);
    }
}
