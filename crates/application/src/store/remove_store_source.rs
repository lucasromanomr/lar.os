use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::store::{SourceCatalogs, SourceId, StoreSources};

use super::RefreshCatalog;

/// Use case: forget an outside source and its apps. Apps already installed
/// from it keep running; they just no longer find newer versions in the store.
/// The built-in source can only be turned off.
#[derive(Clone)]
pub struct RemoveStoreSource {
    sources: Arc<dyn StoreSources>,
    saved: Arc<dyn SourceCatalogs>,
    refresh: RefreshCatalog,
}

impl std::fmt::Debug for RemoveStoreSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoveStoreSource").finish_non_exhaustive()
    }
}

impl RemoveStoreSource {
    pub fn new(
        sources: Arc<dyn StoreSources>,
        saved: Arc<dyn SourceCatalogs>,
        refresh: RefreshCatalog,
    ) -> Self {
        Self {
            sources,
            saved,
            refresh,
        }
    }

    pub async fn execute(&self, id: &SourceId) -> Result<(), DomainError> {
        let all = self.sources.list().await?;
        let source = all
            .iter()
            .find(|s| &s.id == id)
            .ok_or_else(|| DomainError::NotFound(format!("store source {id}")))?;
        if source.builtin {
            return Err(DomainError::conflict(
                "store_source_builtin",
                "the built-in store can be turned off but not removed",
            ));
        }
        self.sources.remove(id).await?;
        self.saved.remove(id).await?;
        self.refresh.rebuild().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::SetStoreSourceEnabled;
    use super::super::fakes::FakeCache;
    use super::super::fakes_sources::{FakeSaved, FakeSource, FakeSources, catalog_of, source};
    use super::*;
    use lar_domain::store::CatalogCache;

    fn id(s: &str) -> SourceId {
        SourceId::parse(s).unwrap()
    }

    #[tokio::test]
    async fn turns_off_and_removes_outside_sources_but_never_the_builtin_one() {
        let (casaos, bear) = (source("casaos", true), source("bear", false));
        let saved = Arc::new(FakeSaved::default());
        saved
            .0
            .lock()
            .unwrap()
            .insert("casaos".into(), Arc::new(catalog_of(&casaos, "v1")));
        saved
            .0
            .lock()
            .unwrap()
            .insert("bear".into(), Arc::new(catalog_of(&bear, "b1")));
        let sources = Arc::new(FakeSources::with(vec![casaos, bear]));
        let cache = Arc::new(FakeCache::default());
        let refresh = RefreshCatalog::new(
            sources.clone(),
            Arc::new(FakeSource::new(Ok(None))),
            saved.clone(),
            cache.clone(),
        );
        let count = || cache.current().unwrap().apps().len();

        let toggle = SetStoreSourceEnabled::new(sources.clone(), refresh.clone());
        toggle.execute(&id("bear"), false).await.unwrap();
        assert_eq!(count(), 4);
        toggle.execute(&id("bear"), true).await.unwrap();
        assert_eq!(count(), 8);

        let remove = RemoveStoreSource::new(sources.clone(), saved.clone(), refresh);
        let err = remove.execute(&id("casaos")).await.unwrap_err();
        assert_eq!(err.code(), Some("store_source_builtin"));
        assert!(matches!(
            remove.execute(&id("nope")).await,
            Err(DomainError::NotFound(_))
        ));
        remove.execute(&id("bear")).await.unwrap();
        assert_eq!(count(), 4);
        assert!(saved.get("bear").is_none());
        assert_eq!(sources.0.lock().unwrap().len(), 1);
    }
}
