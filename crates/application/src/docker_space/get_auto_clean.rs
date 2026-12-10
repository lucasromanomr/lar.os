use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::docker_space::{AutoClean, AutoCleanStore};

/// Use case: whether the weekly cleanup is on, and when it last ran.
#[derive(Clone)]
pub struct GetAutoClean {
    store: Arc<dyn AutoCleanStore>,
}

impl std::fmt::Debug for GetAutoClean {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetAutoClean").finish_non_exhaustive()
    }
}

impl GetAutoClean {
    pub fn new(store: Arc<dyn AutoCleanStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self) -> Result<AutoClean, DomainError> {
        self.store.get().await
    }
}
