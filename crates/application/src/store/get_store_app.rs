use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::store::{AppId, CatalogCache};

use super::ListedApp;

/// Use case: everything about one store app, including its Compose file, and
/// whether it runs on this server. Works for apps of any architecture.
#[derive(Clone)]
pub struct GetStoreApp {
    cache: Arc<dyn CatalogCache>,
    arch: Option<String>,
}

impl std::fmt::Debug for GetStoreApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetStoreApp").finish_non_exhaustive()
    }
}

impl GetStoreApp {
    /// `arch` is the server's Docker platform; `None` means every app runs.
    pub fn new(cache: Arc<dyn CatalogCache>, arch: Option<String>) -> Self {
        Self { cache, arch }
    }

    /// Historical evidence for the exact release being viewed.
    pub fn verification(&self, app: &ListedApp) -> Option<&lar_domain::store::StoreVerification> {
        self.cache.verification(&app.app)
    }

    pub async fn execute(&self, id: &AppId) -> Result<ListedApp, DomainError> {
        let app = self
            .cache
            .current()
            .and_then(|c| c.app(id).cloned())
            .ok_or_else(|| DomainError::NotFound(format!("store app {id}")))?;
        Ok(ListedApp {
            runs_here: self.arch.as_deref().is_none_or(|arch| app.supports(arch)),
            system_access: app.asks_for_system_access(),
            app,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeCache, catalog, id};
    use super::*;

    #[tokio::test]
    async fn finds_by_id() {
        let get = GetStoreApp::new(Arc::new(FakeCache::with(catalog("v1"))), Some("arm64".into()));
        let plex = get.execute(&id("plex")).await.unwrap();
        assert_eq!(plex.app.name, "Plex");
        assert!(plex.runs_here);
        assert!(!get.execute(&id("pihole")).await.unwrap().runs_here);
        let err = get.execute(&id("nope")).await.unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)));
    }

    #[tokio::test]
    async fn not_found_without_catalog() {
        let get = GetStoreApp::new(Arc::new(FakeCache::default()), None);
        assert!(matches!(
            get.execute(&id("plex")).await,
            Err(DomainError::NotFound(_))
        ));
    }
}
