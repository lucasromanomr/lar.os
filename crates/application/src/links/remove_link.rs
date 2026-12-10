use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::links::LinkStore;

/// Use case: take a link shortcut off the desktop.
#[derive(Clone)]
pub struct RemoveLink {
    store: Arc<dyn LinkStore>,
}

impl std::fmt::Debug for RemoveLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoveLink").finish_non_exhaustive()
    }
}

impl RemoveLink {
    pub fn new(store: Arc<dyn LinkStore>) -> Self {
        Self { store }
    }

    /// `NotFound` when there is no such link.
    pub async fn execute(&self, id: i64) -> Result<(), DomainError> {
        self.store.remove(id).await
    }
}
