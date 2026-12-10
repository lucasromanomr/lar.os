use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{Entry, FileStore, RelativePath};

/// Use case: make a new folder.
#[derive(Clone)]
pub struct CreateDirectory {
    store: Arc<dyn FileStore>,
}

impl std::fmt::Debug for CreateDirectory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateDirectory").finish_non_exhaustive()
    }
}

impl CreateDirectory {
    pub fn new(store: Arc<dyn FileStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, path: &RelativePath) -> Result<Entry, DomainError> {
        self.store.create_dir(path).await
    }
}
