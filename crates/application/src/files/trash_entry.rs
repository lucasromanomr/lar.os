use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{FolderBindings, RelativePath, Trash, TrashItem};

/// Use case: delete an item, keeping it in the trash until purged.
#[derive(Clone)]
pub struct TrashEntry {
    bindings: Option<Arc<dyn FolderBindings>>,
    trash: Arc<dyn Trash>,
}

impl std::fmt::Debug for TrashEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TrashEntry").finish_non_exhaustive()
    }
}

impl TrashEntry {
    pub fn new(trash: Arc<dyn Trash>) -> Self {
        Self {
            trash,
            bindings: None,
        }
    }

    /// Include installed apps in path checks for this Files view.
    pub fn with_bindings(mut self, bindings: Arc<dyn FolderBindings>) -> Self {
        self.bindings = Some(bindings);
        self
    }

    pub async fn execute(&self, path: &RelativePath) -> Result<TrashItem, DomainError> {
        if path.is_root() {
            return Err(DomainError::Invalid("the files root cannot be deleted".into()));
        }
        if let Some(bindings) = &self.bindings {
            bindings.require_unbound(path).await?;
        }
        self.trash.put(path).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::Fake;
    use super::*;

    #[tokio::test]
    async fn refuses_the_root_without_touching_the_trash() {
        let fake = Arc::new(Fake::default());
        let err = TrashEntry::new(fake.clone()).execute(&RelativePath::root()).await;
        assert!(matches!(err, Err(DomainError::Invalid(_))));
        assert!(fake.calls().is_empty());
    }

    #[tokio::test]
    async fn trashes_other_items() {
        let fake = Arc::new(Fake::default());
        let item = TrashEntry::new(fake.clone())
            .execute(&RelativePath::parse("old/report.pdf").unwrap())
            .await
            .unwrap();
        assert_eq!(item.name, "report.pdf");
        assert_eq!(fake.calls(), ["trash old/report.pdf"]);
    }
}
