use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::store::{CatalogCache, StoreSource, StoreSources};

/// A source and how many apps it adds to the store now.
#[derive(Debug, Clone)]
pub struct SourceSummary {
    pub source: StoreSource,
    /// 0 for a disabled source, or one that never answered.
    pub app_count: usize,
}

/// Use case: the store's sources, the built-in one first.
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

    pub async fn execute(&self) -> Result<Vec<SourceSummary>, DomainError> {
        let catalog = self.cache.current();
        let count = |source: &StoreSource| {
            catalog.as_ref().map_or(0, |c| {
                c.apps()
                    .iter()
                    .filter(|a| a.store_id == source.id.as_str())
                    .count()
            })
        };
        Ok(self
            .sources
            .list()
            .await?
            .into_iter()
            .map(|source| SourceSummary {
                app_count: count(&source),
                source,
            })
            .collect())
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
        let got: Vec<(&str, usize)> = list.iter().map(|s| (s.source.id.as_str(), s.app_count)).collect();
        assert_eq!(got, [("casaos", 4), ("bear", 0)]);
    }
}
