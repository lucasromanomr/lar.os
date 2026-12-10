use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::store::{AppId, CatalogCache, StoreApp};

/// Use case: everything about one store app, including its Compose file.
#[derive(Clone)]
pub struct GetStoreApp {
    cache: Arc<dyn CatalogCache>,
}

impl std::fmt::Debug for GetStoreApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetStoreApp").finish_non_exhaustive()
    }
}

impl GetStoreApp {
    pub fn new(cache: Arc<dyn CatalogCache>) -> Self {
        Self { cache }
    }

    pub async fn execute(&self, id: &AppId) -> Result<Arc<StoreApp>, DomainError> {
        self.cache
            .current()
            .and_then(|c| c.app(id).cloned())
            .ok_or_else(|| DomainError::NotFound(format!("store app {id}")))
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeCache, catalog, id};
    use super::*;

    #[tokio::test]
    async fn finds_by_id() {
        let get = GetStoreApp::new(Arc::new(FakeCache::with(catalog("v1"))));
        assert_eq!(get.execute(&id("plex")).await.unwrap().name, "Plex");
        let err = get.execute(&id("nope")).await.unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)));
    }

    #[tokio::test]
    async fn not_found_without_catalog() {
        let get = GetStoreApp::new(Arc::new(FakeCache::default()));
        assert!(matches!(
            get.execute(&id("plex")).await,
            Err(DomainError::NotFound(_))
        ));
    }
}
