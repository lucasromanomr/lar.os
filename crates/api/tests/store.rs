#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::store::{self, StoreState};
use lar_application::store::{GetStoreApp, ListCatalog, RefreshCatalog};
use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::store::{
    Catalog, CatalogSource, CatalogStore, Category, PortProtocol, ServicePort, StoreApp,
};
use tower::ServiceExt;

#[derive(Default)]
struct Memory(Mutex<Arc<Catalog>>);

#[async_trait]
impl CatalogStore for Memory {
    fn current(&self) -> Arc<Catalog> {
        self.0.lock().unwrap().clone()
    }

    async fn replace(&self, catalog: Catalog) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Arc::new(catalog);
        Ok(())
    }
}

/// Answers the given catalog, or fails like a store without network.
struct Source(Option<Catalog>);

#[async_trait]
impl CatalogSource for Source {
    async fn fetch(&self) -> Result<Catalog, DomainError> {
        self.0
            .clone()
            .ok_or_else(|| DomainError::external("store download", "offline"))
    }
}

fn store_app(id: &str, category: &str, architectures: &[&str]) -> StoreApp {
    StoreApp {
        id: AppId::parse(id).unwrap(),
        name: id.to_uppercase(),
        tagline: format!("{id} tagline"),
        description: format!("{id} description"),
        category: category.into(),
        developer: "Dev".into(),
        icon: format!("https://example.com/{id}.svg"),
        screenshots: vec!["https://example.com/1.png".into()],
        architectures: architectures.iter().map(|a| (*a).into()).collect(),
        main_service: id.into(),
        web_port: Some(8096),
        web_path: "/web".into(),
        version: "10.9".into(),
        ports: vec![ServicePort {
            service: id.into(),
            published: 8096,
            target: 8096,
            protocol: PortProtocol::Tcp,
        }],
        compose: Arc::from("services: {}\n"),
    }
}

fn catalog() -> Catalog {
    Catalog {
        apps: vec![
            store_app("jellyfin", "Media", &["amd64", "arm64"]),
            store_app("x86app", "Developer", &["amd64"]),
        ],
        categories: vec![Category {
            name: "Media".into(),
            icon: "play-circle-outline".into(),
            description: "Media Apps".into(),
        }],
        refreshed_at: Some(1_700_000_000),
    }
}

fn app(saved: Catalog, source: Source) -> axum::Router {
    let memory = Arc::new(Memory(Mutex::new(Arc::new(saved))));
    let state = StoreState {
        list: ListCatalog::new(memory.clone(), "arm64"),
        get: GetStoreApp::new(memory.clone()),
        refresh: RefreshCatalog::new(Arc::new(source), memory),
    };
    axum::Router::new().nest("/api/v1/store", store::routes(state))
}

async fn send(app: &axum::Router, method: &str, uri: &str) -> (StatusCode, serde_json::Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    )
}

#[tokio::test]
async fn lists_apps_with_categories_and_support_flags() {
    let app = app(catalog(), Source(None));
    let (status, json) = send(&app, "GET", "/api/v1/store/apps").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["arch"], "arm64");
    assert_eq!(json["refreshedAt"], "2023-11-14T22:13:20Z");
    assert_eq!(json["categories"][0]["icon"], "play-circle-outline");
    let apps = json["apps"].as_array().unwrap();
    assert_eq!(apps.len(), 2);
    assert_eq!(apps[0]["id"], "jellyfin");
    assert_eq!(apps[0]["supported"], true);
    assert_eq!(apps[1]["supported"], false);
    assert!(apps[0].get("compose").is_none(), "the listing stays light");
}

#[tokio::test]
async fn filters_by_text_and_category() {
    let app = app(catalog(), Source(None));
    let (_, by_text) = send(&app, "GET", "/api/v1/store/apps?q=X86").await;
    assert_eq!(by_text["apps"].as_array().unwrap().len(), 1);
    let (_, by_category) = send(&app, "GET", "/api/v1/store/apps?category=media").await;
    assert_eq!(by_category["apps"][0]["id"], "jellyfin");
    let (_, none) = send(&app, "GET", "/api/v1/store/apps?q=jelly&category=Developer").await;
    assert!(none["apps"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn details_include_ports_and_compose() {
    let app = app(catalog(), Source(None));
    let (status, json) = send(&app, "GET", "/api/v1/store/apps/jellyfin").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["name"], "JELLYFIN");
    assert_eq!(json["supported"], true);
    assert_eq!(json["webPath"], "/web");
    assert_eq!(json["ports"][0]["protocol"], "tcp");
    assert_eq!(json["compose"], "services: {}\n");
    let (missing, body) = send(&app, "GET", "/api/v1/store/apps/nope").await;
    assert_eq!(missing, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "not_found");
}

#[tokio::test]
async fn refresh_replaces_the_catalog() {
    let app = app(Catalog::default(), Source(Some(catalog())));
    let (_, empty) = send(&app, "GET", "/api/v1/store/apps").await;
    assert_eq!(empty["refreshedAt"], serde_json::Value::Null);
    let (status, json) = send(&app, "POST", "/api/v1/store/refresh").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["appCount"], 2);
    let (_, listed) = send(&app, "GET", "/api/v1/store/apps").await;
    assert_eq!(listed["apps"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn failed_refresh_keeps_the_old_catalog_and_hides_details() {
    let app = app(catalog(), Source(None));
    let (status, json) = send(&app, "POST", "/api/v1/store/refresh").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(json["error"], "something went wrong on the server");
    let (_, listed) = send(&app, "GET", "/api/v1/store/apps").await;
    assert_eq!(listed["apps"].as_array().unwrap().len(), 2);
}
