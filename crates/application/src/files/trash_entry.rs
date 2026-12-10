use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{RelativePath, Trash, TrashItem};

/// Use case: delete an item, keeping it in the trash until purged.
#[derive(Clone)]
pub struct TrashEntry {
    trash: Arc<dyn Trash>,
}

impl std::fmt::Debug for TrashEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TrashEntry").finish_non_exhaustive()
    }
}

impl TrashEntry {
    pub fn new(trash: Arc<dyn Trash>) -> Self {
        Self { trash }
    }

    pub async fn execute(&self, path: &RelativePath) -> Result<TrashItem, DomainError> {
        if path.is_root() {
            return Err(DomainError::Invalid("the files root cannot be deleted".into()));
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
