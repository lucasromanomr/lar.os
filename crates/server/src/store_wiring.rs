//! Builds the store feature: the catalog cache, its CasaOS source and the
//! daily refresh task.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use lar_api::store::StoreState;
use lar_application::store::{GetStoreApp, GetStoreHome, ListCategories, ListStoreApps, RefreshCatalog};
use lar_infrastructure::store::{CasaosCatalogSource, FileCatalogCache};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// The store's use cases, reading the catalog from `<data_dir>/store` and
/// refreshing it from `store_url`.
pub fn build(data_dir: &Path, store_url: &str) -> anyhow::Result<StoreState> {
    let store_dir = data_dir.join("store");
    let catalog = Arc::new(FileCatalogCache::new(&store_dir));
    let arch = Some(docker_arch().to_owned());
    Ok(StoreState {
        home: GetStoreHome::new(catalog.clone(), arch.clone()),
        list_apps: ListStoreApps::new(catalog.clone(), arch.clone()),
        get_app: GetStoreApp::new(catalog.clone()),
        list_categories: ListCategories::new(catalog.clone(), arch),
        refresh: RefreshCatalog::new(
            Arc::new(CasaosCatalogSource::new(
                store_url.to_owned(),
                store_dir,
                CasaosCatalogSource::MAX_BYTES,
            )?),
            catalog,
        ),
    })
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

/// Docker's name for this machine's CPU, as app catalogs list it.
fn docker_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => other,
    }
}
