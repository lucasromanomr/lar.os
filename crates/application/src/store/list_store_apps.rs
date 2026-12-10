use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::store::{CatalogCache, SearchText, StoreApp};

/// Which apps to list. Empty filter: all of them.
#[derive(Debug, Clone, Default)]
pub struct StoreAppFilter {
    /// Category name, ignoring case.
    pub category: Option<String>,
    pub query: Option<SearchText>,
}

/// Use case: browse and search the store, sorted by name. Only apps that run
/// on this server are listed when its architecture is known.
#[derive(Clone)]
pub struct ListStoreApps {
    cache: Arc<dyn CatalogCache>,
    arch: Option<String>,
}

impl std::fmt::Debug for ListStoreApps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListStoreApps")
            .field("arch", &self.arch)
            .finish_non_exhaustive()
    }
}

impl ListStoreApps {
    /// `arch` is the server's Docker platform (`arm64` on the Pi); `None` lists everything.
    pub fn new(cache: Arc<dyn CatalogCache>, arch: Option<String>) -> Self {
        Self { cache, arch }
    }

    /// No catalog yet (first start without network): an empty list.
    pub async fn execute(&self, filter: &StoreAppFilter) -> Result<Vec<Arc<StoreApp>>, DomainError> {
        let Some(catalog) = self.cache.current() else {
            return Ok(Vec::new());
        };
        Ok(catalog
            .apps()
            .iter()
            .filter(|a| self.arch.as_deref().is_none_or(|arch| a.supports(arch)))
            .filter(|a| {
                filter
                    .category
                    .as_deref()
                    .is_none_or(|c| a.category.eq_ignore_ascii_case(c.trim()))
            })
            .filter(|a| filter.query.as_ref().is_none_or(|q| a.matches(q)))
            .cloned()
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeCache, catalog};
    use super::*;

    async fn ids(arch: Option<&str>, category: Option<&str>, q: Option<&str>) -> Vec<String> {
        let list = ListStoreApps::new(Arc::new(FakeCache::with(catalog("v1"))), arch.map(Into::into));
        let filter = StoreAppFilter {
            category: category.map(Into::into),
            query: q.and_then(SearchText::new),
        };
        list.execute(&filter)
            .await
            .unwrap()
            .iter()
            .map(|a| a.id.to_string())
            .collect()
    }

    #[tokio::test]
    async fn lists_everything_sorted_by_name() {
        assert_eq!(
            ids(None, None, None).await,
            ["acao", "jellyfin", "pihole", "plex"]
        );
    }

    #[tokio::test]
    async fn hides_apps_for_other_architectures() {
        assert_eq!(ids(Some("arm64"), None, None).await, ["acao", "jellyfin", "plex"]);
    }

    #[tokio::test]
    async fn filters_by_category_and_text() {
        assert_eq!(ids(None, Some("media"), None).await, ["jellyfin", "plex"]);
        assert_eq!(ids(None, None, Some("ACAO")).await, ["acao"]);
        assert_eq!(ids(None, None, Some("português")).await.len(), 4);
        assert_eq!(ids(None, Some("Media"), Some("jelly")).await, ["jellyfin"]);
        assert!(ids(None, Some("Nope"), None).await.is_empty());
    }

    #[tokio::test]
    async fn empty_without_catalog() {
        let list = ListStoreApps::new(Arc::new(FakeCache::default()), None);
        assert!(list.execute(&StoreAppFilter::default()).await.unwrap().is_empty());
    }
}
