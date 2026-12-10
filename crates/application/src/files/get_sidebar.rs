//! Reading the folders pinned in the Files sidebar.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{SidebarPlaces, SidebarStore};

/// Use case: the saved sidebar, or `None` when the UI should show its defaults.
#[derive(Clone)]
pub struct GetSidebar {
    store: Arc<dyn SidebarStore>,
}

impl std::fmt::Debug for GetSidebar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetSidebar").finish_non_exhaustive()
    }
}

impl GetSidebar {
    pub fn new(store: Arc<dyn SidebarStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self) -> Result<Option<SidebarPlaces>, DomainError> {
        self.store.load().await
    }
}
