//! The store routes over in-memory ports: a world holding the joined catalog,
//! the sources and their saved catalogs, and a fake downloader.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::store::{self, StoreState};
use lar_application::store::{
    AddStoreSource, GetStoreApp, GetStoreHome, ListCategories, ListStoreApps, ListStoreSources,
    RefreshCatalog, RemoveStoreSource, SetStoreSourceEnabled,
};
use lar_domain::DomainError;
use lar_domain::store::{
    AppId, Catalog, CatalogCache, CatalogSource, FetchedCatalog, LocalizedText, SourceCatalogs, SourceId,
    SourceKind, SourceUrl, StoreApp, StoreCategory, StoreSource, StoreSources,
};
use tower::ServiceExt;

pub fn app(id: &str, name: &str, category: &str, archs: &[&str]) -> StoreApp {
    StoreApp {
        id: AppId::parse(id).unwrap(),
        store_id: "casaos".into(),
        source_app_id: Some(format!("org.example.{id}")),
        name: name.into(),
        tagline: LocalizedText::new(format!("{name} in English"), Some(format!("{name} em português"))),
        description: LocalizedText::new("Long text", None),
        release_notes: LocalizedText::new("Fixes", Some("Correções".into())),
        notes: LocalizedText::default(),
        category: category.into(),
        developer: "Acme".into(),
        author: "Packager".into(),
        icon: format!("https://cdn.example/{id}.svg"),
        thumbnail: None,
        screenshots: vec!["https://cdn.example/1.png".into()],
        architectures: archs.iter().map(|a| (*a).to_owned()).collect(),
        main_service: id.into(),
        web_port: Some(8096),
        web_path: "/web".into(),
        web_scheme: Default::default(),
        version: "10.9".into(),
        updated_at: Some("2026-10-09".into()),
        compose: format!("services:\n  {id}:\n    image: acme/{id}\n"),
    }
}

fn host_network(mut app: StoreApp) -> StoreApp {
    app.compose.push_str("    network_mode: host\n");
    app
}

/// Jellyfin, Plex (amd64 only) and Pi-hole (host network).
pub fn catalog(etag: &str) -> Catalog {
    Catalog::new(
        vec![
            app("jellyfin", "Jellyfin", "Media", &["amd64", "arm64"]),
            app("plex", "Plex", "Media", &["amd64"]),
            host_network(app("pihole", "Pi-hole", "Networking", &["arm64"])),
        ],
        vec![StoreCategory {
            name: "Media".into(),
            icon: Some("play-circle-outline".into()),
            count: 0,
        }],
        vec![AppId::parse("jellyfin").unwrap(), AppId::parse("plex").unwrap()],
        vec![AppId::parse("pihole").unwrap()],
        UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Some(etag.into()),
    )
}

/// The sample catalog as source `id` sends it.
pub fn catalog_of(id: &str, etag: &str) -> Catalog {
    let c = catalog(etag);
    let apps = c
        .apps()
        .iter()
        .map(|a| StoreApp {
            store_id: id.into(),
            ..(**a).clone()
        })
        .collect();
    Catalog::new(
        apps,
        c.categories().to_vec(),
        c.featured().to_vec(),
        c.recommended().to_vec(),
        c.fetched_at(),
        c.source_etag().map(str::to_owned),
    )
}

pub fn source(id: &str, builtin: bool) -> StoreSource {
    StoreSource {
        id: SourceId::parse(id).unwrap(),
        name: format!("{id} store"),
        url: SourceUrl::parse(&format!("https://{id}.example/store.zip")).unwrap(),
        kind: SourceKind::Casaos,
        enabled: true,
        builtin,
    }
}

#[derive(Default)]
pub struct MemoryCache(pub Mutex<Option<Arc<Catalog>>>);

#[async_trait]
impl CatalogCache for MemoryCache {
    async fn load(&self) -> Result<Option<Arc<Catalog>>, DomainError> {
        Ok(self.current())
    }

    async fn save(&self, catalog: Catalog) -> Result<Arc<Catalog>, DomainError> {
        let c = Arc::new(catalog);
        *self.0.lock().unwrap() = Some(c.clone());
        Ok(c)
    }

    fn current(&self) -> Option<Arc<Catalog>> {
        self.0.lock().unwrap().clone()
    }
}

#[derive(Default)]
pub struct MemorySources(pub Mutex<Vec<StoreSource>>);

#[async_trait]
impl StoreSources for MemorySources {
    async fn list(&self) -> Result<Vec<StoreSource>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }

    async fn add(&self, source: &StoreSource) -> Result<(), DomainError> {
        self.0.lock().unwrap().push(source.clone());
        Ok(())
    }

    async fn set_enabled(&self, id: &SourceId, enabled: bool) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let s = all
            .iter_mut()
            .find(|s| &s.id == id)
            .ok_or_else(|| DomainError::NotFound(id.to_string()))?;
        s.enabled = enabled;
        Ok(())
    }

    async fn remove(&self, id: &SourceId) -> Result<(), DomainError> {
        self.0.lock().unwrap().retain(|s| &s.id != id);
        Ok(())
    }
}

#[derive(Default)]
pub struct MemorySaved(pub Mutex<HashMap<String, Arc<Catalog>>>);

#[async_trait]
impl SourceCatalogs for MemorySaved {
    async fn load(&self, source: &SourceId) -> Result<Option<Arc<Catalog>>, DomainError> {
        Ok(self.0.lock().unwrap().get(source.as_str()).cloned())
    }

    async fn save(&self, source: &SourceId, catalog: Catalog) -> Result<Arc<Catalog>, DomainError> {
        let c = Arc::new(catalog);
        self.0.lock().unwrap().insert(source.to_string(), c.clone());
        Ok(c)
    }

    async fn remove(&self, source: &SourceId) -> Result<(), DomainError> {
        self.0.lock().unwrap().remove(source.as_str());
        Ok(())
    }
}

/// Every source answers the same: `Some(etag)` a new catalog (or "unchanged"
/// when asked with that etag); `None`: offline.
pub struct FakeSource(pub Option<&'static str>);

#[async_trait]
impl CatalogSource for FakeSource {
    async fn fetch(
        &self,
        source: &StoreSource,
        etag: Option<&str>,
    ) -> Result<Option<FetchedCatalog>, DomainError> {
        match self.0 {
            Some(new) if etag == Some(new) => Ok(None),
            Some(new) => Ok(Some(FetchedCatalog {
                catalog: catalog_of(source.id.as_str(), new),
                kind: SourceKind::Casaos,
            })),
            None => Err(DomainError::external(
                "app catalog download",
                "connection refused",
            )),
        }
    }
}

/// The store's state, shared by every router built from it.
pub struct World {
    pub cache: Arc<MemoryCache>,
    pub sources: Arc<MemorySources>,
    pub saved: Arc<MemorySaved>,
}

impl World {
    /// Only the built-in source, nothing downloaded yet.
    pub fn empty() -> Self {
        Self {
            cache: Arc::default(),
            sources: Arc::new(MemorySources(Mutex::new(vec![source("casaos", true)]))),
            saved: Arc::default(),
        }
    }

    /// The built-in source with the sample catalog saved and in the store.
    pub fn loaded() -> Self {
        let w = Self::empty();
        *w.cache.0.lock().unwrap() = Some(Arc::new(catalog_of("casaos", "\"v1\"")));
        w.saved
            .0
            .lock()
            .unwrap()
            .insert("casaos".into(), Arc::new(catalog_of("casaos", "\"v1\"")));
        w
    }

    pub fn router(&self, source: FakeSource) -> axum::Router {
        let arch = Some("arm64".to_owned());
        let cache = self.cache.clone();
        let fetcher = Arc::new(source);
        let refresh = RefreshCatalog::new(
            self.sources.clone(),
            fetcher.clone(),
            self.saved.clone(),
            cache.clone(),
        );
        let state = StoreState {
            home: GetStoreHome::new(cache.clone(), arch.clone()),
            list_apps: ListStoreApps::new(cache.clone(), arch.clone()),
            get_app: GetStoreApp::new(cache.clone(), arch.clone()),
            list_categories: ListCategories::new(cache.clone(), arch),
            list_sources: ListStoreSources::new(self.sources.clone(), cache),
            add_source: AddStoreSource::new(
                self.sources.clone(),
                fetcher,
                self.saved.clone(),
                refresh.clone(),
            ),
            set_source_enabled: SetStoreSourceEnabled::new(self.sources.clone(), refresh.clone()),
            remove_source: RemoveStoreSource::new(self.sources.clone(), self.saved.clone(), refresh.clone()),
            refresh,
        };
        axum::Router::new().nest("/api/v1/store", store::routes(state))
    }
}

/// A store already holding the sample catalog, with the sources offline.
pub fn loaded() -> axum::Router {
    World::loaded().router(FakeSource(None))
}

pub async fn send_json(
    app: axum::Router,
    method: &str,
    uri: &str,
    body: Option<serde_json::Value>,
) -> (StatusCode, serde_json::Value) {
    let mut req = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(json) => {
            req = req.header("content-type", "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let res = app.oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    )
}

pub async fn send(app: axum::Router, method: &str, uri: &str) -> (StatusCode, serde_json::Value) {
    send_json(app, method, uri, None).await
}

pub fn ids(json: &serde_json::Value) -> Vec<&str> {
    json.as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap())
        .collect()
}
