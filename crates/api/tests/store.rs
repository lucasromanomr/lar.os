#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::store::{self, StoreState};
use lar_application::store::{GetStoreApp, GetStoreHome, ListCategories, ListStoreApps, RefreshCatalog};
use lar_domain::DomainError;
use lar_domain::store::{
    AppId, Catalog, CatalogCache, CatalogSource, LocalizedText, StoreApp, StoreCategory,
};
use tower::ServiceExt;

fn app(id: &str, name: &str, category: &str, archs: &[&str]) -> StoreApp {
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

fn catalog(etag: &str) -> Catalog {
    Catalog::new(
        vec![
            app("jellyfin", "Jellyfin", "Media", &["amd64", "arm64"]),
            app("plex", "Plex", "Media", &["amd64"]),
            app("pihole", "Pi-hole", "Networking", &["arm64"]),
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

#[derive(Default)]
struct MemoryCache(Mutex<Option<Arc<Catalog>>>);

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

/// `Some(etag)`: a new catalog; `None`: offline.
struct FakeSource(Option<&'static str>);

#[async_trait]
impl CatalogSource for FakeSource {
    async fn fetch(&self, etag: Option<&str>) -> Result<Option<Catalog>, DomainError> {
        match self.0 {
            Some(new) if etag == Some(new) => Ok(None),
            Some(new) => Ok(Some(catalog(new))),
            None => Err(DomainError::external(
                "app catalog download",
                "connection refused",
            )),
        }
    }
}

fn router(cache: Arc<MemoryCache>, source: FakeSource) -> axum::Router {
    let arch = Some("arm64".to_owned());
    let state = StoreState {
        home: GetStoreHome::new(cache.clone(), arch.clone()),
        list_apps: ListStoreApps::new(cache.clone(), arch.clone()),
        get_app: GetStoreApp::new(cache.clone(), arch.clone()),
        list_categories: ListCategories::new(cache.clone(), arch),
        refresh: RefreshCatalog::new(Arc::new(source), cache),
    };
    axum::Router::new().nest("/api/v1/store", store::routes(state))
}

/// A store already holding the sample catalog, with the source offline.
fn loaded() -> axum::Router {
    let cache = MemoryCache::default();
    *cache.0.lock().unwrap() = Some(Arc::new(catalog("\"v1\"")));
    router(Arc::new(cache), FakeSource(None))
}

async fn send(app: axum::Router, method: &str, uri: &str) -> (StatusCode, serde_json::Value) {
    let res = app
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    )
}

fn ids(json: &serde_json::Value) -> Vec<&str> {
    json.as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn home_lists_picks_for_this_server() {
    let (status, json) = send(loaded(), "GET", "/api/v1/store").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ids(&json["featured"]), ["jellyfin"]);
    assert_eq!(ids(&json["recommended"]), ["pihole"]);
    assert_eq!(json["featured"][0]["tagline"], "Jellyfin em português");
    assert_eq!(json["featured"][0]["webPort"], 8096);
    assert_eq!(json["categories"][0]["name"], "Media");
    assert_eq!(json["categories"][0]["icon"], "play-circle-outline");
    assert_eq!(json["categories"][0]["count"], 1);
    assert_eq!(json["categories"][1]["icon"], serde_json::Value::Null);
    assert_eq!(json["appCount"], 2);
    assert_eq!(json["fetchedAt"], "2023-11-14T22:13:20Z");
}

#[tokio::test]
async fn home_without_catalog_is_empty() {
    let (status, json) = send(router(Arc::default(), FakeSource(None)), "GET", "/api/v1/store").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["appCount"], 0);
    assert_eq!(json["fetchedAt"], serde_json::Value::Null);
}

#[tokio::test]
async fn list_filters_and_stays_light() {
    let (status, json) = send(loaded(), "GET", "/api/v1/store/apps").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ids(&json), ["jellyfin", "pihole"]);
    assert!(json[0].get("description").is_none());
    assert!(json[0].get("compose").is_none());

    let (_, json) = send(loaded(), "GET", "/api/v1/store/apps?category=networking").await;
    assert_eq!(ids(&json), ["pihole"]);
    let (_, json) = send(loaded(), "GET", "/api/v1/store/apps?q=PORTUGU%C3%8AS&lang=en").await;
    assert_eq!(ids(&json), ["jellyfin", "pihole"]);
    assert_eq!(json[0]["tagline"], "Jellyfin in English");
    let (_, json) = send(loaded(), "GET", "/api/v1/store/apps?q=hole&category=").await;
    assert_eq!(ids(&json), ["pihole"]);
    assert_eq!(json[0]["runsHere"], true);
}

#[tokio::test]
async fn list_can_show_every_architecture_and_sort_by_update() {
    let (status, json) = send(loaded(), "GET", "/api/v1/store/apps?arch=all&sort=updated").await;
    assert_eq!(status, StatusCode::OK);
    // Same date everywhere: the name order stays.
    assert_eq!(ids(&json), ["jellyfin", "pihole", "plex"]);
    assert_eq!(json[2]["runsHere"], false);
    assert_eq!(json[2]["updatedAt"], "2026-10-09");
    let (_, json) = send(loaded(), "GET", "/api/v1/store/apps?arch=here&sort=name").await;
    assert_eq!(ids(&json), ["jellyfin", "pihole"]);
}

#[tokio::test]
async fn detail_has_everything_in_the_chosen_language() {
    let (status, json) = send(loaded(), "GET", "/api/v1/store/apps/plex?lang=pt-BR").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["name"], "Plex");
    assert_eq!(json["storeId"], "casaos");
    assert_eq!(json["description"], "Long text");
    assert_eq!(json["releaseNotes"], "Correções");
    assert_eq!(json["mainService"], "plex");
    assert_eq!(json["webPath"], "/web");
    assert_eq!(json["updatedAt"], "2026-10-09");
    assert_eq!(json["runsHere"], false);
    assert_eq!(json["screenshots"][0], "https://cdn.example/1.png");
    assert!(json["compose"].as_str().unwrap().contains("image: acme/plex"));
}

#[tokio::test]
async fn bad_input_is_rejected() {
    for uri in [
        "/api/v1/store/apps/nope",
        "/api/v1/store/apps/Bad_Id",
        "/api/v1/store/apps?lang=de",
        "/api/v1/store/apps?arch=riscv",
        "/api/v1/store/apps?sort=stars",
        "/api/v1/store?lang=xx",
    ] {
        let (status, json) = send(loaded(), "GET", uri).await;
        let expected = if uri.ends_with("nope") {
            "not_found"
        } else if uri.ends_with("Bad_Id") {
            "app_id_invalid"
        } else {
            "invalid"
        };
        assert_eq!(json["code"], expected, "{uri}");
        assert!(status.is_client_error(), "{uri}");
    }
}

#[tokio::test]
async fn categories_count_apps_for_this_server() {
    let (status, json) = send(loaded(), "GET", "/api/v1/store/categories").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json.as_array().unwrap().len(), 2);
    assert_eq!(json[1]["name"], "Networking");
    assert_eq!(json[1]["count"], 1);
}

#[tokio::test]
async fn refresh_downloads_then_reports_unchanged() {
    let cache = Arc::new(MemoryCache::default());
    let (status, json) = send(
        router(cache.clone(), FakeSource(Some("\"v2\""))),
        "POST",
        "/api/v1/store/refresh",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["changed"], true);
    assert_eq!(json["appCount"], 3);
    let (_, json) = send(
        router(cache, FakeSource(Some("\"v2\""))),
        "POST",
        "/api/v1/store/refresh",
    )
    .await;
    assert_eq!(json["changed"], false);
    assert_eq!(json["fetchedAt"], "2023-11-14T22:13:20Z");
}

#[tokio::test]
async fn failed_refresh_hides_details_and_keeps_the_catalog() {
    let cache = Arc::new(MemoryCache::default());
    *cache.0.lock().unwrap() = Some(Arc::new(catalog("\"v1\"")));
    let (status, json) = send(
        router(cache.clone(), FakeSource(None)),
        "POST",
        "/api/v1/store/refresh",
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(!json["error"].as_str().unwrap().contains("refused"));
    assert_eq!(cache.current().unwrap().source_etag(), Some("\"v1\""));
    let (_, json) = send(router(cache, FakeSource(None)), "GET", "/api/v1/store/apps").await;
    assert_eq!(ids(&json), ["jellyfin", "pihole"]);
}
