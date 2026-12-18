use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{Entry, FileStore, FolderBindings, RelativePath};

/// Use case: move an item into another folder, keeping its name.
#[derive(Clone)]
pub struct MoveEntry {
    bindings: Option<Arc<dyn FolderBindings>>,
    store: Arc<dyn FileStore>,
}

impl std::fmt::Debug for MoveEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MoveEntry").finish_non_exhaustive()
    }
}

impl MoveEntry {
    pub fn new(store: Arc<dyn FileStore>) -> Self {
        Self {
            store,
            bindings: None,
        }
    }

    /// Include installed apps in path checks for this Files view.
    pub fn with_bindings(mut self, bindings: Arc<dyn FolderBindings>) -> Self {
        self.bindings = Some(bindings);
        self
    }

    pub async fn execute(&self, from: &RelativePath, to_dir: &RelativePath) -> Result<Entry, DomainError> {
        if from.is_root() {
            return Err(DomainError::Invalid("the files root cannot be moved".into()));
        }
        if let Some(bindings) = &self.bindings {
            bindings.require_unbound(from).await?;
        }
        self.store.move_into(from, to_dir).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::Fake;
    use super::*;

    #[tokio::test]
    async fn refuses_the_root_without_touching_the_store() {
        let fake = Arc::new(Fake::default());
        let to = RelativePath::parse("x").unwrap();
        let err = MoveEntry::new(fake.clone())
            .execute(&RelativePath::root(), &to)
            .await;
        assert!(matches!(err, Err(DomainError::Invalid(_))));
        assert!(fake.calls().is_empty());
    }

    #[tokio::test]
    async fn moves_other_items() {
        let fake = Arc::new(Fake::default());
        MoveEntry::new(fake.clone())
            .execute(&RelativePath::parse("a").unwrap(), &RelativePath::root())
            .await
            .unwrap();
        assert_eq!(fake.calls(), ["move a "]);
    }
}
