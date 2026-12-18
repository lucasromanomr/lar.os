use std::sync::Arc;
use std::time::SystemTime;

use futures_util::lock::Mutex;
use lar_domain::DomainError;
use lar_domain::store::{
    Catalog, CatalogCache, CatalogSource, SourceCatalogs, SourceId, StoreSource, StoreSources, merge_catalogs,
};

/// What a refresh did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshOutcome {
    /// At least one source had a new catalog, downloaded and saved.
    pub changed: bool,
    /// Apps in the store now (0 when there is none).
    pub app_count: usize,
    /// When the store's catalog was put together.
    pub fetched_at: Option<SystemTime>,
    /// Sources that could not be read this time; they keep their last catalog.
    pub failed: Vec<SourceId>,
}

/// Use case: download every enabled source's catalog again if it changed, and
/// put the store's catalog together from them (see `merge_catalogs`).
/// A source that fails keeps the catalog it had; when every source fails the
/// refresh is an error and the store is left as it was.
///
/// Refreshes run one at a time across clones (the daily task, the API and the
/// source changes share one), so a slow download can never save an older
/// catalog over one a later refresh already saved.
#[derive(Clone)]
pub struct RefreshCatalog {
    sources: Arc<dyn StoreSources>,
    fetcher: Arc<dyn CatalogSource>,
    saved: Arc<dyn SourceCatalogs>,
    cache: Arc<dyn CatalogCache>,
    running: Arc<Mutex<()>>,
}

impl std::fmt::Debug for RefreshCatalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RefreshCatalog").finish_non_exhaustive()
    }
}

impl RefreshCatalog {
    /// `cache` holds the store's joined catalog; `saved` each source's own.
    pub fn new(
        sources: Arc<dyn StoreSources>,
        fetcher: Arc<dyn CatalogSource>,
        saved: Arc<dyn SourceCatalogs>,
        cache: Arc<dyn CatalogCache>,
    ) -> Self {
        Self {
            sources,
            fetcher,
            saved,
            cache,
            running: Arc::default(),
        }
    }

    /// Refreshes downloadable sources while keeping the bundled selection available.
    pub async fn execute(&self) -> Result<RefreshOutcome, DomainError> {
        let _running = self.running.lock().await;
        // On startup the local selection is ready before the disk cache.
        if self.cache.current().is_none_or(|c| c.downloaded_at().is_none()) {
            self.cache.load().await?;
        }
        let enabled = self.enabled_sources().await?;
        let mut parts = Vec::new();
        let mut changed = false;
        let mut failed = Vec::new();
        let mut first_error = None;
        for source in &enabled {
            let held = self.saved.load(&source.id).await?;
            match self
                .fetcher
                .fetch(source, held.as_ref().and_then(|c| c.source_etag()))
                .await
            {
                Ok(Some(fresh)) => {
                    parts.push((source, self.saved.save(&source.id, fresh.catalog).await?));
                    changed = true;
                }
                Ok(None) => parts.extend(held.map(|c| (source, c))),
                Err(e) => {
                    tracing::warn!(source = %source.id, error = %e, "store source refresh failed; keeping its saved catalog");
                    failed.push(source.id.clone());
                    parts.extend(held.map(|c| (source, c)));
                    first_error.get_or_insert(e);
                }
            }
        }
        // A missing aggregate can still be reconstructed from individual
        // archives, including when every upstream is offline or unchanged.
        let current = self
            .cache
            .current()
            .filter(|c| parts.is_empty() || c.downloaded_at().is_some());
        if let Some(e) = first_error.filter(|_| failed.len() == enabled.len()) {
            if current.is_none() && !parts.is_empty() {
                self.save_merged(&parts).await?;
            }
            return Err(e);
        }
        let catalog = match current {
            Some(c) if !changed => c,
            _ => self.save_merged(&parts).await?,
        };
        Ok(outcome(changed, &catalog, failed))
    }

    /// Puts the store's catalog together again from what each source saved,
    /// without downloading: after a source is added, turned on or off, or removed.
    pub async fn rebuild(&self) -> Result<RefreshOutcome, DomainError> {
        let _running = self.running.lock().await;
        let enabled = self.enabled_sources().await?;
        let mut parts = Vec::new();
        for source in &enabled {
            parts.extend(self.saved.load(&source.id).await?.map(|c| (source, c)));
        }
        let catalog = self.save_merged(&parts).await?;
        Ok(outcome(false, &catalog, Vec::new()))
    }

    async fn enabled_sources(&self) -> Result<Vec<StoreSource>, DomainError> {
        let sources = self.sources.list().await?;
        Ok(sources.into_iter().filter(|s| s.enabled).collect())
    }

    /// Joins the enabled sources' saved catalogs and makes the result the store's.
    async fn save_merged(&self, parts: &[(&StoreSource, Arc<Catalog>)]) -> Result<Arc<Catalog>, DomainError> {
        let pairs: Vec<(&StoreSource, &Catalog)> = parts.iter().map(|(s, c)| (*s, c.as_ref())).collect();
        self.cache.save(merge_catalogs(&pairs, SystemTime::now())).await
    }
}

fn outcome(changed: bool, catalog: &Catalog, failed: Vec<SourceId>) -> RefreshOutcome {
    RefreshOutcome {
        changed,
        app_count: catalog.apps().len(),
        fetched_at: catalog.downloaded_at(),
        failed,
    }
}

#[cfg(test)]
#[path = "refresh_catalog_tests.rs"]
mod tests;
