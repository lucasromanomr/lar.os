//! Source counts from one published catalog snapshot.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::store::{CatalogCache, LAROS_STORE, StoreSource, StoreSources};

/// A source and how many apps it adds to the store now.
#[derive(Debug, Clone)]
pub struct SourceSummary {
    pub source: StoreSource,
    /// 0 for a disabled source, or one that never answered.
    pub app_count: usize,
}

/// The local selection has no network address or editable source record.
#[derive(Debug, Clone)]
pub struct SourceList {
    /// How many apps the current release ships with.
    pub bundled_count: usize,
    /// Downloadable catalogs in the order configured on the server.
    pub sources: Vec<SourceSummary>,
}

/// Use case: the store's built-in selection and downloadable catalogs.
#[derive(Clone)]
pub struct ListStoreSources {
    sources: Arc<dyn StoreSources>,
    cache: Arc<dyn CatalogCache>,
}

impl std::fmt::Debug for ListStoreSources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListStoreSources").finish_non_exhaustive()
    }
}

impl ListStoreSources {
    pub fn new(sources: Arc<dyn StoreSources>, cache: Arc<dyn CatalogCache>) -> Self {
        Self { sources, cache }
    }

    /// Reads counts from a single store snapshot even if a refresh finishes concurrently.
    pub async fn execute(&self) -> Result<SourceList, DomainError> {
        let sources = self.sources.list().await?;
        let catalog = self.cache.current();
        let count = |id: &str| {
            catalog
                .as_ref()
                .map_or(0, |c| c.apps().iter().filter(|a| a.store_id == id).count())
        };
        Ok(SourceList {
            bundled_count: count(LAROS_STORE),
            sources: sources
                .into_iter()
                .map(|source| SourceSummary {
                    app_count: count(source.id.as_str()),
                    source,
                })
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::FakeCache;
    use super::super::fakes_sources::{FakeSources, catalog_of, source};
    use super::*;

    #[tokio::test]
    async fn counts_each_sources_apps_in_the_store() {
        let casaos = source("casaos", true);
        let cache = FakeCache::with(catalog_of(&casaos, "v1"));
        let sources = FakeSources::with(vec![casaos, source("bear", false)]);
        let list = ListStoreSources::new(Arc::new(sources), Arc::new(cache))
            .execute()
            .await
            .unwrap();
        assert_eq!(list.bundled_count, 0);
        let got: Vec<(&str, usize)> = list
            .sources
            .iter()
            .map(|s| (s.source.id.as_str(), s.app_count))
            .collect();
        assert_eq!(got, [("casaos", 4), ("bear", 0)]);
    }
}
