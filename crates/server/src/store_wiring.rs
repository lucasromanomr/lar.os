//! Builds the store feature: the joined catalog cache, the sources (the
//! built-in Compose store and the ones the user adds) and the daily refresh task.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use lar_api::store::StoreState;
use lar_application::store::{
    AddStoreSource, GetStoreApp, GetStoreHome, ListCategories, ListStoreApps, ListStoreSources,
    RefreshCatalog, RemoveStoreSource, SetStoreSourceEnabled,
};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::apps::docker_arch;
use lar_infrastructure::store::{
    ArchiveCatalogSource, FileCatalogCache, FileSourceCatalogs, SqliteStoreSources,
};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// The store's use cases. The joined catalog lives in `<data_dir>/store`, each
/// source's own in `<data_dir>/store/sources/<id>`; the built-in source reads `store_url`.
/// Also hands back the catalog, which the apps feature reads to install store apps.
pub fn build(
    data_dir: &Path,
    db: SqlitePool,
    store_url: &str,
) -> anyhow::Result<(StoreState, Arc<FileCatalogCache>)> {
    let store_dir = data_dir.join("store");
    let catalog = Arc::new(FileCatalogCache::with_selection(&store_dir)?);
    let sources = Arc::new(SqliteStoreSources::new(db, store_url));
    let saved = Arc::new(FileSourceCatalogs::new(store_dir.join("sources")));
    let fetcher = Arc::new(ArchiveCatalogSource::new(
        store_dir,
        ArchiveCatalogSource::MAX_BYTES,
    )?);
    let refresh = RefreshCatalog::new(sources.clone(), fetcher.clone(), saved.clone(), catalog.clone());
    let arch = Some(docker_arch().to_owned());
    let state = StoreState {
        home: GetStoreHome::new(catalog.clone(), arch.clone()),
        list_apps: ListStoreApps::new(catalog.clone(), arch.clone()),
        get_app: GetStoreApp::new(catalog.clone(), arch.clone()),
        list_categories: ListCategories::new(catalog.clone(), arch),
        list_sources: ListStoreSources::new(sources.clone(), catalog.clone()),
        add_source: AddStoreSource::new(sources.clone(), fetcher, saved.clone(), refresh.clone()),
        set_source_enabled: SetStoreSourceEnabled::new(sources.clone(), refresh.clone()),
        remove_source: RemoveStoreSource::new(sources, saved, refresh.clone()),
        refresh,
    };
    Ok((state, catalog))
}

/// Brings the app catalog up to date at start and every day after. The first
/// pass also loads the copy saved on disk, so the store works offline.
pub fn spawn_daily_refresh(refresh: RefreshCatalog, shutdown: CancellationToken) -> JoinHandle<()> {
    const PERIOD: Duration = Duration::from_secs(24 * 60 * 60);
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(PERIOD);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                () = shutdown.cancelled() => return,
                _ = ticks.tick() => {}
            }
            tokio::select! {
                () = shutdown.cancelled() => return,
                result = refresh.execute() => match result {
                    Ok(out) => tracing::info!(changed = out.changed, apps = out.app_count, "app catalog refreshed"),
                    Err(e) => tracing::warn!(error = %e, "app catalog refresh failed; keeping the saved catalog"),
                },
            }
        }
    })
}
