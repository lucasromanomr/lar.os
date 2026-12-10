use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::store::{Catalog, CatalogSource, CatalogStore};

/// Use case: download the store's catalog again and keep it. When the download
/// fails, the catalog already kept stays in use.
#[derive(Clone)]
pub struct RefreshCatalog {
    source: Arc<dyn CatalogSource>,
    store: Arc<dyn CatalogStore>,
}

impl std::fmt::Debug for RefreshCatalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RefreshCatalog").finish_non_exhaustive()
    }
}

impl RefreshCatalog {
    pub fn new(source: Arc<dyn CatalogSource>, store: Arc<dyn CatalogStore>) -> Self {
        Self { source, store }
    }

    pub async fn execute(&self) -> Result<Arc<Catalog>, DomainError> {
        let catalog = self.source.fetch().await?;
        if catalog.apps.is_empty() {
            return Err(DomainError::external("store download", "the catalog has no apps"));
        }
        self.store.replace(catalog).await?;
        Ok(self.store.current())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::fakes::{FixedSource, MemoryStore, catalog, store_with};

    #[tokio::test]
    async fn keeps_the_downloaded_catalog() {
        let store = Arc::new(MemoryStore::default());
        let refreshed = RefreshCatalog::new(Arc::new(FixedSource(Some(catalog()))), store.clone())
            .execute()
            .await
            .unwrap();
        assert_eq!(refreshed.apps.len(), 2);
        assert_eq!(store.current().apps.len(), 2);
    }

    #[tokio::test]
    async fn failed_or_empty_download_keeps_the_old_catalog() {
        for source in [FixedSource(None), FixedSource(Some(Default::default()))] {
            let store = store_with(catalog());
            let err = RefreshCatalog::new(Arc::new(source), store.clone())
                .execute()
                .await;
            assert!(matches!(err, Err(DomainError::External { .. })));
            assert_eq!(store.current().apps.len(), 2);
        }
    }
}
