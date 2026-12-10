use std::sync::Arc;
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::store::{CatalogCache, CatalogSource};

/// What a refresh did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefreshOutcome {
    /// A new catalog was downloaded and saved.
    pub changed: bool,
    /// Apps in the catalog now in use (0 when there is none).
    pub app_count: usize,
    /// When the catalog now in use was downloaded.
    pub fetched_at: Option<SystemTime>,
}

/// Use case: download the app catalog again if it changed, and keep it.
/// A failed download never touches the catalog already held.
#[derive(Clone)]
pub struct RefreshCatalog {
    source: Arc<dyn CatalogSource>,
    cache: Arc<dyn CatalogCache>,
}

impl std::fmt::Debug for RefreshCatalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RefreshCatalog").finish_non_exhaustive()
    }
}

impl RefreshCatalog {
    pub fn new(source: Arc<dyn CatalogSource>, cache: Arc<dyn CatalogCache>) -> Self {
        Self { source, cache }
    }

    pub async fn execute(&self) -> Result<RefreshOutcome, DomainError> {
        // After a restart the memory is empty: read the disk first, so the
        // store works offline and the download can be skipped when unchanged.
        let held = match self.cache.current() {
            Some(c) => Some(c),
            None => self.cache.load().await?,
        };
        let etag = held.as_ref().and_then(|c| c.source_etag());
        let now_in_use = match self.source.fetch(etag).await? {
            Some(fresh) => Some((true, self.cache.save(fresh).await?)),
            None => held.map(|c| (false, c)),
        };
        Ok(match now_in_use {
            Some((changed, c)) => RefreshOutcome {
                changed,
                app_count: c.apps().len(),
                fetched_at: Some(c.fetched_at()),
            },
            None => RefreshOutcome {
                changed: false,
                app_count: 0,
                fetched_at: None,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeCache, FakeSource, catalog};
    use super::*;

    fn refresh(source: &Arc<FakeSource>, cache: &Arc<FakeCache>) -> RefreshCatalog {
        RefreshCatalog::new(source.clone(), cache.clone())
    }

    #[tokio::test]
    async fn saves_a_changed_catalog() {
        let source = Arc::new(FakeSource::new(Ok(Some("v2"))));
        let cache = Arc::new(FakeCache::with(catalog("v1")));
        let out = refresh(&source, &cache).execute().await.unwrap();
        assert!(out.changed);
        assert_eq!(out.app_count, 4);
        assert_eq!(*source.asked_with.lock().unwrap(), [Some("v1".to_owned())]);
        assert_eq!(cache.current().unwrap().source_etag(), Some("v2"));
    }

    #[tokio::test]
    async fn loads_the_disk_before_asking() {
        let source = Arc::new(FakeSource::new(Ok(None)));
        let cache = Arc::new(FakeCache::with(catalog("v1")));
        *cache.memory.lock().unwrap() = None;
        let out = refresh(&source, &cache).execute().await.unwrap();
        assert!(!out.changed);
        assert_eq!(out.app_count, 4);
        assert_eq!(*source.asked_with.lock().unwrap(), [Some("v1".to_owned())]);
        assert!(cache.current().is_some());
    }

    #[tokio::test]
    async fn first_run_fetches_without_etag() {
        let source = Arc::new(FakeSource::new(Ok(Some("v1"))));
        let cache = Arc::new(FakeCache::default());
        let out = refresh(&source, &cache).execute().await.unwrap();
        assert!(out.changed);
        assert_eq!(*source.asked_with.lock().unwrap(), [None]);
    }

    #[tokio::test]
    async fn failure_keeps_the_cache() {
        let source = Arc::new(FakeSource::new(Err("offline")));
        let cache = Arc::new(FakeCache::with(catalog("v1")));
        let err = refresh(&source, &cache).execute().await.unwrap_err();
        assert!(matches!(err, DomainError::External { .. }));
        assert_eq!(cache.current().unwrap().source_etag(), Some("v1"));
        assert!(cache.on_disk.lock().unwrap().is_some());
    }

    #[tokio::test]
    async fn failed_save_keeps_the_old_catalog() {
        let source = Arc::new(FakeSource::new(Ok(Some("v2"))));
        let cache = Arc::new(FakeCache {
            fail_save: true,
            ..FakeCache::with(catalog("v1"))
        });
        assert!(refresh(&source, &cache).execute().await.is_err());
        assert_eq!(cache.current().unwrap().source_etag(), Some("v1"));
    }
}
