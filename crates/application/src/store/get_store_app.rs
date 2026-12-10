use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::store::{CatalogStore, StoreApp};

/// Use case: everything the store knows about one app.
#[derive(Clone)]
pub struct GetStoreApp {
    store: Arc<dyn CatalogStore>,
}

impl std::fmt::Debug for GetStoreApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetStoreApp").finish_non_exhaustive()
    }
}

impl GetStoreApp {
    pub fn new(store: Arc<dyn CatalogStore>) -> Self {
        Self { store }
    }

    pub fn execute(&self, id: &str) -> Result<StoreApp, DomainError> {
        self.store
            .current()
            .find(id)
            .cloned()
            .ok_or_else(|| DomainError::NotFound(format!("app \"{id}\"")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::fakes::{catalog, store_with};

    #[test]
    fn finds_by_id() {
        let get = GetStoreApp::new(store_with(catalog()));
        assert_eq!(get.execute("gitea").unwrap().name, "GITEA");
        assert!(matches!(get.execute("nope"), Err(DomainError::NotFound(_))));
    }
}
