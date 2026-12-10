use std::sync::Arc;

use lar_domain::store::{CatalogStore, Category, StoreApp};

/// Use case: browse the store, optionally searching and picking a category.
#[derive(Clone)]
pub struct ListCatalog {
    store: Arc<dyn CatalogStore>,
    arch: String,
}

impl std::fmt::Debug for ListCatalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListCatalog").finish_non_exhaustive()
    }
}

/// One answer of the store listing.
#[derive(Debug, Clone)]
pub struct CatalogPage {
    pub apps: Vec<StoreApp>,
    /// Every category, whatever the filter.
    pub categories: Vec<Category>,
    /// Unix seconds UTC; `None` when no catalog was ever downloaded.
    pub refreshed_at: Option<i64>,
    /// Docker platform name of this server, to tell which apps can run here.
    pub arch: String,
}

impl ListCatalog {
    /// `arch` is this server's Docker platform name (`arm64` on the Pi).
    pub fn new(store: Arc<dyn CatalogStore>, arch: impl Into<String>) -> Self {
        Self {
            store,
            arch: arch.into(),
        }
    }

    /// This server's Docker platform name.
    pub fn arch(&self) -> &str {
        &self.arch
    }

    pub fn execute(&self, query: &str, category: Option<&str>) -> CatalogPage {
        let catalog = self.store.current();
        let mut apps: Vec<StoreApp> = catalog.search(query, category).cloned().collect();
        apps.sort_by_cached_key(|a| a.name.to_lowercase());
        CatalogPage {
            apps,
            categories: catalog.categories.clone(),
            refreshed_at: catalog.refreshed_at,
            arch: self.arch.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::fakes::{MemoryStore, catalog, store_with};

    #[test]
    fn lists_sorted_by_name_and_filters() {
        let list = ListCatalog::new(store_with(catalog()), "arm64");
        let page = list.execute("", None);
        let ids: Vec<_> = page.apps.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["gitea", "jellyfin"]);
        assert_eq!(page.categories.len(), 1);
        assert_eq!(page.refreshed_at, Some(1_700_000_000));
        assert_eq!(page.arch, "arm64");
        assert_eq!(list.execute("", Some("media")).apps.len(), 1);
        assert_eq!(list.execute("gitea tag", None).apps.len(), 1);
    }

    #[test]
    fn empty_store_answers_an_empty_page() {
        let page = ListCatalog::new(Arc::new(MemoryStore::default()), "arm64").execute("", None);
        assert!(page.apps.is_empty());
        assert_eq!(page.refreshed_at, None);
    }
}
