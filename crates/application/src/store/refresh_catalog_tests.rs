use super::super::fakes::{FakeCache, catalog};
use super::super::fakes_sources::{FakeSaved, FakeSource, FakeSources, catalog_of, source};
use super::*;

struct World {
    sources: Arc<FakeSources>,
    fetcher: Arc<FakeSource>,
    saved: Arc<FakeSaved>,
    cache: Arc<FakeCache>,
}

impl World {
    /// The built-in source with `v1` saved and in the store, answering `reply`.
    fn new(reply: Result<Option<&str>, &'static str>) -> Self {
        let casaos = source("casaos", true);
        let saved = FakeSaved::default();
        saved
            .0
            .lock()
            .unwrap()
            .insert("casaos".into(), Arc::new(catalog_of(&casaos, "v1")));
        Self {
            sources: Arc::new(FakeSources::with(vec![casaos])),
            fetcher: Arc::new(FakeSource::new(reply)),
            saved: Arc::new(saved),
            cache: Arc::new(FakeCache::with(catalog("v1"))),
        }
    }

    fn refresh(&self) -> RefreshCatalog {
        RefreshCatalog::new(
            self.sources.clone(),
            self.fetcher.clone(),
            self.saved.clone(),
            self.cache.clone(),
        )
    }

    fn store_ids(&self) -> Vec<String> {
        self.cache
            .current()
            .unwrap()
            .apps()
            .iter()
            .map(|a| a.id.to_string())
            .collect()
    }
}

#[tokio::test]
async fn saves_a_changed_catalog_and_joins_it() {
    let w = World::new(Ok(Some("v2")));
    let out = w.refresh().execute().await.unwrap();
    assert!(out.changed);
    assert_eq!(out.app_count, 4);
    assert!(out.failed.is_empty());
    assert_eq!(w.fetcher.etags(), [Some("v1".to_owned())]);
    assert_eq!(w.saved.get("casaos").unwrap().source_etag(), Some("v2"));
    let joined = w.cache.current().unwrap();
    assert_eq!(joined.source_etag(), None);
    assert!(joined.apps().iter().all(|a| a.store_id == "casaos"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn overlapping_refreshes_run_one_after_the_other() {
    let w = World::new(Ok(Some("v2")));
    let a = w.refresh();
    let b = a.clone();
    let (ra, rb) = tokio::join!(a.execute(), b.execute());
    ra.unwrap();
    rb.unwrap();
    assert_eq!(
        w.fetcher.max_parallel.load(std::sync::atomic::Ordering::SeqCst),
        1
    );
    // The second one starts from what the first one saved.
    assert_eq!(w.fetcher.etags(), [Some("v1".to_owned()), Some("v2".to_owned())]);
}

#[tokio::test]
async fn loads_the_disk_before_asking_and_keeps_it_when_unchanged() {
    let w = World::new(Ok(None));
    *w.cache.memory.lock().unwrap() = None;
    let out = w.refresh().execute().await.unwrap();
    assert!(!out.changed);
    assert_eq!(out.app_count, 4);
    assert!(w.cache.current().is_some());
}

#[tokio::test]
async fn a_bundled_selection_does_not_hide_a_saved_catalog_or_prevent_recovery() {
    let local = || {
        Catalog::bundled(vec![super::super::fakes::app(
            "laros--test",
            "Test",
            "Tools",
            &[],
        )])
    };
    let w = World::new(Ok(None));
    *w.cache.memory.lock().unwrap() = Some(Arc::new(local()));
    w.refresh().execute().await.unwrap();
    assert_eq!(w.cache.current().unwrap().source_etag(), Some("v1"));

    for reply in [Ok(None), Err("offline")] {
        let mut w = World::new(reply);
        w.cache = Arc::new(FakeCache::with(local()));
        let result = w.refresh().execute().await;
        assert_eq!(result.is_err(), reply.is_err());
        assert!(w.store_ids().contains(&"plex".to_string()));
    }
}

#[tokio::test]
async fn first_run_fetches_without_etag() {
    let w = World::new(Ok(Some("v1")));
    w.saved.0.lock().unwrap().clear();
    let out = w.refresh().execute().await.unwrap();
    assert!(out.changed);
    assert_eq!(w.fetcher.etags(), [None]);
}

#[tokio::test]
async fn failure_of_every_source_keeps_the_store() {
    let w = World::new(Err("offline"));
    let err = w.refresh().execute().await.unwrap_err();
    assert!(matches!(err, DomainError::External { .. }));
    assert_eq!(w.cache.current().unwrap().source_etag(), Some("v1"));
}

#[tokio::test]
async fn one_failing_source_keeps_its_saved_apps() {
    let w = World::new(Ok(Some("v2")));
    let bear = source("bear", false);
    w.saved
        .0
        .lock()
        .unwrap()
        .insert("bear".into(), Arc::new(catalog_of(&bear, "b1")));
    w.sources.0.lock().unwrap().push(bear);
    let fetcher = Arc::new(FakeSource::new(Ok(Some("v2"))).answering("bear", Err("down")));
    let refresh = RefreshCatalog::new(w.sources.clone(), fetcher, w.saved.clone(), w.cache.clone());
    let out = refresh.execute().await.unwrap();
    assert_eq!(out.failed, [SourceId::parse("bear").unwrap()]);
    assert_eq!(out.app_count, 8);
    assert!(w.store_ids().contains(&"bear-plex".to_owned()));
}

#[tokio::test]
async fn disabled_sources_are_not_asked_and_leave_on_rebuild() {
    let w = World::new(Ok(None));
    let mut bear = source("bear", false);
    w.saved
        .0
        .lock()
        .unwrap()
        .insert("bear".into(), Arc::new(catalog_of(&bear, "b1")));
    bear.enabled = false;
    w.sources.0.lock().unwrap().push(bear);
    w.refresh().execute().await.unwrap();
    assert_eq!(w.fetcher.asked_with.lock().unwrap().len(), 1);

    w.sources
        .set_enabled(&SourceId::parse("bear").unwrap(), true)
        .await
        .unwrap();
    let out = w.refresh().rebuild().await.unwrap();
    assert_eq!(out.app_count, 8);
    assert_eq!(
        w.fetcher.asked_with.lock().unwrap().len(),
        1,
        "rebuild downloads nothing"
    );

    w.sources
        .set_enabled(&SourceId::parse("casaos").unwrap(), false)
        .await
        .unwrap();
    w.refresh().rebuild().await.unwrap();
    assert!(w.store_ids().iter().all(|id| id.starts_with("bear-")));
}

#[tokio::test]
async fn failed_save_keeps_the_old_catalog() {
    let mut w = World::new(Ok(Some("v2")));
    w.cache = Arc::new(FakeCache {
        fail_save: true,
        ..FakeCache::with(catalog("v1"))
    });
    assert!(w.refresh().execute().await.is_err());
    assert_eq!(w.cache.current().unwrap().source_etag(), Some("v1"));
}
