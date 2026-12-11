use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::store::{
    CatalogSource, SourceCatalogs, SourceId, SourceKind, SourceUrl, StoreSource, StoreSources,
};

use super::{RefreshCatalog, SourceSummary};

/// Use case: add an outside store by its address. The archive is downloaded
/// and read before the source is kept, so a wrong address or a store in another
/// layout is refused right away instead of failing every night.
#[derive(Clone)]
pub struct AddStoreSource {
    sources: Arc<dyn StoreSources>,
    fetcher: Arc<dyn CatalogSource>,
    saved: Arc<dyn SourceCatalogs>,
    refresh: RefreshCatalog,
}

impl std::fmt::Debug for AddStoreSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AddStoreSource").finish_non_exhaustive()
    }
}

impl AddStoreSource {
    pub fn new(
        sources: Arc<dyn StoreSources>,
        fetcher: Arc<dyn CatalogSource>,
        saved: Arc<dyn SourceCatalogs>,
        refresh: RefreshCatalog,
    ) -> Self {
        Self {
            sources,
            fetcher,
            saved,
            refresh,
        }
    }

    pub async fn execute(&self, name: &str, url: &str) -> Result<SourceSummary, DomainError> {
        let name = StoreSource::name(name)?;
        let url = SourceUrl::parse(url)?;
        let existing = self.sources.list().await?;
        if existing.iter().any(|s| s.url == url) {
            return Err(DomainError::conflict(
                "store_source_exists",
                "this store is already added",
            ));
        }
        let ids: Vec<SourceId> = existing.into_iter().map(|s| s.id).collect();
        let mut source = StoreSource {
            id: SourceId::from_name(&name, &ids),
            name,
            url,
            kind: SourceKind::Casaos,
            enabled: true,
            builtin: false,
        };
        let unreachable = || {
            DomainError::invalid(
                "store_source_unreachable",
                "the address did not give a store in the CasaOS or umbrelOS layout",
            )
        };
        let fetched = match self.fetcher.fetch(&source, None).await {
            Ok(Some(f)) => f,
            Ok(None) => return Err(unreachable()),
            Err(e) => {
                tracing::info!(url = source.url.as_str(), error = %e, "new store source could not be read");
                return Err(unreachable());
            }
        };
        source.kind = fetched.kind;
        let app_count = fetched.catalog.apps().len();
        self.saved.save(&source.id, fetched.catalog).await?;
        self.sources.add(&source).await?;
        self.refresh.rebuild().await?;
        Ok(SourceSummary { source, app_count })
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::FakeCache;
    use super::super::fakes_sources::{FakeSaved, FakeSource, FakeSources, catalog_of, source};
    use super::*;
    use lar_domain::store::CatalogCache;

    struct World {
        sources: Arc<FakeSources>,
        saved: Arc<FakeSaved>,
        cache: Arc<FakeCache>,
        add: AddStoreSource,
    }

    fn world(reply: Result<Option<&str>, &'static str>) -> World {
        world_of(FakeSource::new(reply))
    }

    fn world_of(fetcher: FakeSource) -> World {
        let casaos = source("casaos", true);
        let saved = Arc::new(FakeSaved::default());
        saved
            .0
            .lock()
            .unwrap()
            .insert("casaos".into(), Arc::new(catalog_of(&casaos, "v1")));
        let sources = Arc::new(FakeSources::with(vec![casaos]));
        let fetcher = Arc::new(fetcher);
        let cache = Arc::new(FakeCache::default());
        let refresh = RefreshCatalog::new(sources.clone(), fetcher.clone(), saved.clone(), cache.clone());
        let add = AddStoreSource::new(sources.clone(), fetcher, saved.clone(), refresh);
        World {
            sources,
            saved,
            cache,
            add,
        }
    }

    #[tokio::test]
    async fn reads_the_store_then_keeps_it_and_adds_its_apps() {
        let w = world(Ok(Some("b1")));
        let added = w
            .add
            .execute(" Big Bear ", "https://bear.example/main.zip")
            .await
            .unwrap();
        assert_eq!(added.source.id.as_str(), "bigbear");
        assert_eq!(added.source.name, "Big Bear");
        assert_eq!(added.app_count, 4);
        assert_eq!(added.source.kind, SourceKind::Casaos);
        assert!(w.saved.get("bigbear").is_some());
        assert_eq!(w.sources.0.lock().unwrap().len(), 2);
        assert_eq!(w.cache.current().unwrap().apps().len(), 8);
    }

    #[tokio::test]
    async fn keeps_the_layout_the_archive_had() {
        let w = world_of(FakeSource::new(Ok(Some("u1"))).of_kind(SourceKind::Umbrel));
        let added = w
            .add
            .execute("Sparkles", "https://sparkles.example/main.zip")
            .await
            .unwrap();
        assert_eq!(added.source.kind, SourceKind::Umbrel);
        assert_eq!(w.sources.0.lock().unwrap()[1].kind, SourceKind::Umbrel);
    }

    #[tokio::test]
    async fn refuses_bad_input_and_unreadable_stores() {
        let w = world(Err("not a store"));
        let code = |e: DomainError| e.code();
        assert_eq!(
            code(w.add.execute("", "https://a.example/s.zip").await.unwrap_err()),
            Some("store_source_name_invalid")
        );
        assert_eq!(
            code(w.add.execute("A", "http://a.example/s.zip").await.unwrap_err()),
            Some("store_source_url_invalid")
        );
        assert_eq!(
            code(
                w.add
                    .execute("A", "https://casaos.example/store.zip")
                    .await
                    .unwrap_err()
            ),
            Some("store_source_exists")
        );
        assert_eq!(
            code(w.add.execute("A", "https://a.example/s.zip").await.unwrap_err()),
            Some("store_source_unreachable")
        );
        assert_eq!(w.sources.0.lock().unwrap().len(), 1, "nothing kept");
    }
}
