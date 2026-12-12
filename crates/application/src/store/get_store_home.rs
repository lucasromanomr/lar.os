use std::cmp::Reverse;
use std::sync::Arc;
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::store::{AppId, CatalogCache, LAROS_STORE, StoreApp, StoreCategory};

/// The store's front page.
#[derive(Debug, Clone, Default)]
pub struct StoreHome {
    pub featured: Vec<Arc<StoreApp>>,
    pub recommended: Vec<Arc<StoreApp>>,
    /// The apps the catalogs changed last, newest first (only apps with a date).
    pub recently_updated: Vec<Arc<StoreApp>>,
    pub categories: Vec<StoreCategory>,
    /// Apps this server can install.
    pub app_count: usize,
    /// When the catalog was downloaded; `None` means there is no catalog yet.
    pub fetched_at: Option<SystemTime>,
}

/// How many apps the "recently updated" shelf shows.
const RECENT: usize = 12;

/// Use case: the store's front page, with only apps that run on this server.
#[derive(Clone)]
pub struct GetStoreHome {
    cache: Arc<dyn CatalogCache>,
    arch: Option<String>,
}

impl std::fmt::Debug for GetStoreHome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetStoreHome")
            .field("arch", &self.arch)
            .finish_non_exhaustive()
    }
}

impl GetStoreHome {
    pub fn new(cache: Arc<dyn CatalogCache>, arch: Option<String>) -> Self {
        Self { cache, arch }
    }

    pub async fn execute(&self) -> Result<StoreHome, DomainError> {
        let Some(catalog) = self.cache.current() else {
            return Ok(StoreHome::default());
        };
        let runs_here = |a: &StoreApp| self.arch.as_deref().is_none_or(|arch| a.supports(arch));
        let pick = |ids: &[AppId]| -> Vec<Arc<StoreApp>> {
            ids.iter()
                .filter_map(|id| catalog.app(id))
                .filter(|a| runs_here(a))
                .cloned()
                .collect()
        };
        let mut recently_updated: Vec<Arc<StoreApp>> = catalog
            .apps()
            .iter()
            .filter(|a| a.store_id != LAROS_STORE && a.updated_at.is_some() && runs_here(a))
            .cloned()
            .collect();
        // Stable: same-day apps keep the catalog's name order. `YYYY-MM-DD` compares as text.
        recently_updated.sort_by_key(|a| Reverse(a.updated_at.clone()));
        recently_updated.truncate(RECENT);
        Ok(StoreHome {
            featured: pick(catalog.featured()),
            recommended: pick(catalog.recommended()),
            recently_updated,
            categories: catalog.categories_for(self.arch.as_deref()),
            app_count: catalog.apps().iter().filter(|a| runs_here(a)).count(),
            fetched_at: catalog.downloaded_at(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeCache, catalog};
    use super::*;

    fn names(apps: &[Arc<StoreApp>]) -> Vec<&str> {
        apps.iter().map(|a| a.name.as_str()).collect()
    }

    #[tokio::test]
    async fn keeps_catalog_order_and_this_server_only() {
        let home = GetStoreHome::new(Arc::new(FakeCache::with(catalog("v1"))), Some("arm64".into()))
            .execute()
            .await
            .unwrap();
        assert_eq!(names(&home.featured), ["Jellyfin"]);
        assert_eq!(names(&home.recommended), ["Ação"]);
        assert_eq!(names(&home.recently_updated), ["Plex", "Jellyfin"]);
        assert_eq!(home.categories.len(), 2);
        assert_eq!(home.app_count, 3);
        assert!(home.fetched_at.is_some());
    }

    #[tokio::test]
    async fn all_apps_without_arch() {
        let home = GetStoreHome::new(Arc::new(FakeCache::with(catalog("v1"))), None)
            .execute()
            .await
            .unwrap();
        assert_eq!(names(&home.featured), ["Pi-hole", "Jellyfin"]);
        assert_eq!(home.app_count, 4);
    }

    #[tokio::test]
    async fn empty_without_catalog() {
        let home = GetStoreHome::new(Arc::new(FakeCache::default()), None)
            .execute()
            .await
            .unwrap();
        assert!(home.featured.is_empty());
        assert_eq!(home.fetched_at, None);
    }
}
