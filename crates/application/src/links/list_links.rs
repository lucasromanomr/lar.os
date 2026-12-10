use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::links::{Link, LinkStore};

/// Use case: every link shortcut, in the order they were added.
#[derive(Clone)]
pub struct ListLinks {
    store: Arc<dyn LinkStore>,
}

impl std::fmt::Debug for ListLinks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListLinks").finish_non_exhaustive()
    }
}

impl ListLinks {
    pub fn new(store: Arc<dyn LinkStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self) -> Result<Vec<Link>, DomainError> {
        self.store.list().await
    }
}
