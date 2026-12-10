use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::desktop::{DesktopLayout, DesktopLayoutStore};

/// Use case: where each desktop icon was placed.
#[derive(Clone)]
pub struct GetDesktopLayout {
    store: Arc<dyn DesktopLayoutStore>,
}

impl std::fmt::Debug for GetDesktopLayout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetDesktopLayout").finish_non_exhaustive()
    }
}

impl GetDesktopLayout {
    pub fn new(store: Arc<dyn DesktopLayoutStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self) -> Result<DesktopLayout, DomainError> {
        self.store.load().await
    }
}
