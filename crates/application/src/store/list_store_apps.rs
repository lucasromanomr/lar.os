use std::cmp::Reverse;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::store::{CatalogCache, SearchText, StoreApp};

use super::SystemAccessIndex;

/// Order of a store listing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StoreSort {
    /// By name, ignoring case and accents (the catalog's own order).
    #[default]
    Name,
    /// Most recently changed in the catalog first; apps without a date last, by name.
    Updated,
}

/// Which apps to list. Empty filter: every app that runs here, by name.
#[derive(Debug, Clone, Default)]
pub struct StoreAppFilter {
    /// Category name, ignoring case.
    pub category: Option<String>,
    pub query: Option<SearchText>,
    /// Only apps of this source (`casaos`, or an added store's id).
    pub source: Option<String>,
    /// Also list apps made for other architectures (marked as not running here).
    pub all_architectures: bool,
    pub sort: StoreSort,
    /// Leave out apps that ask for system access (host network, devices, Docker...).
    pub without_system_access: bool,
}

/// One app of a listing and whether it runs on this server.
#[derive(Debug, Clone)]
pub struct ListedApp {
    pub app: Arc<StoreApp>,
    pub runs_here: bool,
    /// Whether installing it grants powers beyond an isolated container.
    pub system_access: bool,
}

/// Use case: browse and search the store. Only apps that run on this server
/// are listed, unless the filter asks for every architecture.
#[derive(Clone)]
pub struct ListStoreApps {
    cache: Arc<dyn CatalogCache>,
    arch: Option<String>,
    access: Arc<SystemAccessIndex>,
}

impl std::fmt::Debug for ListStoreApps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListStoreApps")
            .field("arch", &self.arch)
            .finish_non_exhaustive()
    }
}

impl ListStoreApps {
    /// `arch` is the server's Docker platform (`arm64` on the Pi); `None` means every app runs.
    pub fn new(cache: Arc<dyn CatalogCache>, arch: Option<String>) -> Self {
        Self {
            cache,
            arch,
            access: Arc::default(),
        }
    }

    /// No catalog yet (first start without network): an empty list.
    pub async fn execute(&self, filter: &StoreAppFilter) -> Result<Vec<ListedApp>, DomainError> {
        let Some(catalog) = self.cache.current() else {
            return Ok(Vec::new());
        };
        let access = self.access.of(&catalog);
        let mut listed: Vec<ListedApp> = catalog
            .apps()
            .iter()
            .map(|a| ListedApp {
                runs_here: self.arch.as_deref().is_none_or(|arch| a.supports(arch)),
                system_access: access.contains(&a.id),
                app: a.clone(),
            })
            .filter(|l| l.runs_here || filter.all_architectures)
            .filter(|l| {
                filter
                    .category
                    .as_deref()
                    .is_none_or(|c| l.app.category.eq_ignore_ascii_case(c.trim()))
            })
            .filter(|l| filter.query.as_ref().is_none_or(|q| l.app.matches(q)))
            .filter(|l| filter.source.as_deref().is_none_or(|s| l.app.store_id == s))
            .filter(|l| !(filter.without_system_access && l.system_access))
            .collect();
        if filter.sort == StoreSort::Updated {
            // Stable sort: apps with the same date keep the catalog's name order.
            // `YYYY-MM-DD` dates compare correctly as text.
            listed.sort_by_key(|l| Reverse(l.app.updated_at.clone()));
        }
        Ok(listed)
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeCache, catalog};
    use super::*;

    async fn listed(arch: Option<&str>, filter: StoreAppFilter) -> Vec<ListedApp> {
        let list = ListStoreApps::new(Arc::new(FakeCache::with(catalog("v1"))), arch.map(Into::into));
        list.execute(&filter).await.unwrap()
    }

    async fn ids(arch: Option<&str>, category: Option<&str>, q: Option<&str>) -> Vec<String> {
        let filter = StoreAppFilter {
            category: category.map(Into::into),
            query: q.and_then(SearchText::new),
            ..StoreAppFilter::default()
        };
        listed(arch, filter)
            .await
            .iter()
            .map(|l| l.app.id.to_string())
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
    async fn filters_by_source() {
        let only = |source: &str| StoreAppFilter {
            source: Some(source.into()),
            ..StoreAppFilter::default()
        };
        assert_eq!(listed(None, only("test")).await.len(), 4);
        assert!(listed(None, only("bigbear")).await.is_empty());
    }

    #[tokio::test]
    async fn marks_and_hides_apps_that_ask_for_system_access() {
        let every = listed(None, StoreAppFilter::default()).await;
        let marked: Vec<&str> = every
            .iter()
            .filter(|l| l.system_access)
            .map(|l| l.app.id.as_str())
            .collect();
        assert_eq!(marked, ["pihole"]);
        let filter = StoreAppFilter {
            without_system_access: true,
            ..StoreAppFilter::default()
        };
        assert_eq!(listed(None, filter).await.len(), 3);
    }

    #[tokio::test]
    async fn hides_apps_for_other_architectures() {
        assert_eq!(ids(Some("arm64"), None, None).await, ["acao", "jellyfin", "plex"]);
    }

    #[tokio::test]
    async fn lists_other_architectures_when_asked_and_marks_them() {
        let filter = StoreAppFilter {
            all_architectures: true,
            ..StoreAppFilter::default()
        };
        let got: Vec<(String, bool)> = listed(Some("arm64"), filter)
            .await
            .into_iter()
            .map(|l| (l.app.id.to_string(), l.runs_here))
            .collect();
        assert_eq!(
            got,
            [
                ("acao".into(), true),
                ("jellyfin".into(), true),
                ("pihole".into(), false),
                ("plex".into(), true)
            ]
        );
    }

    #[tokio::test]
    async fn sorts_by_most_recent_update_then_name() {
        let filter = StoreAppFilter {
            sort: StoreSort::Updated,
            ..StoreAppFilter::default()
        };
        let got: Vec<String> = listed(None, filter)
            .await
            .iter()
            .map(|l| l.app.id.to_string())
            .collect();
        // plex 2026-12-01, pihole and jellyfin 2026-11-02 (by name), acao without a date.
        assert_eq!(got, ["plex", "jellyfin", "pihole", "acao"]);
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
