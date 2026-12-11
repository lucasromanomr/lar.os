#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with the other tests
mod support {
    pub mod no_session;
    pub mod wireguard_world;
}

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::wireguard::{self, WireguardState};
use lar_application::wireguard::{
    ConfigureServer, CreateClient, DeleteClient, GetClientFile, GetWireguard, InstallWireguardTools,
    SetClientEnabled,
};
use serde_json::{Value, json};
use support::no_session::without_session;
use support::wireguard_world::world;
use tower::ServiceExt;

fn app() -> Router {
    let (wg, _) = world();
    let state = WireguardState {
        get: GetWireguard::new(wg.clone()),
        configure: ConfigureServer::new(wg.clone()),
        install: InstallWireguardTools::new(wg.clone()),
        create_client: CreateClient::new(wg.clone()),
        set_client: SetClientEnabled::new(wg.clone()),
        delete_client: DeleteClient::new(wg.clone()),
        client_file: GetClientFile::new(wg),
    };
    Router::new().nest("/api/v1/wireguard", wireguard::routes(state))
}

/// Status and JSON body (`null` when there is none).
async fn call(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, (), Value) {
    let request = Request::builder().method(method).uri(uri);
    let request = match body {
        Some(b) => request
            .header("content-type", "application/json")
            .body(Body::from(b.to_string())),
        None => request.body(Body::empty()),
    };
    let response = app.clone().oneshot(request.unwrap()).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, (), serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

fn form(port: u16) -> Value {
    json!({
        "enabled": true, "endpoint": "casa.example.com", "port": port,
        "subnet": "10.14.0.0/24", "routeAll": false, "dns": "1.1.1.1"
    })
}

#[tokio::test]
async fn shows_wg_easy_and_suggests_around_it() {
    let (status, _, body) = call(&app(), "GET", "/api/v1/wireguard", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["server"], Value::Null);
    assert_eq!(body["suggestedPort"], 51822);
    assert_eq!(body["suggestedSubnet"], "10.14.0.0/24");
    assert_eq!(body["foreign"][0]["name"], "lar-wireguard");
    assert_eq!(body["foreign"][0]["ports"], json!([51820]));
    assert_eq!(body["lan"], json!(["192.168.8.0/24"]));
}

#[tokio::test]
async fn refuses_wg_easys_port_and_bad_input() {
    let app = app();
    let (status, _, body) = call(&app, "PUT", "/api/v1/wireguard", Some(form(51820))).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "wireguard_port_in_use");
    assert_eq!(body["params"]["suggestion"], "51822");
    let mut bad = form(51822);
    bad["endpoint"] = json!("not a host");
    let (status, _, body) = call(&app, "PUT", "/api/v1/wireguard", Some(bad)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "wireguard_bad_endpoint");
    let (status, _, body) = call(
        &app,
        "POST",
        "/api/v1/wireguard/clients",
        Some(json!({ "name": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "wireguard_not_configured");
}

#[tokio::test]
async fn sets_up_adds_a_device_and_exports_it() {
    let app = app();
    let (status, _, body) = call(&app, "PUT", "/api/v1/wireguard", Some(form(51822))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["running"], true);
    assert_eq!(body["server"]["address"], "10.14.0.1");
    assert!(body["server"].get("privateKey").is_none());

    let (status, _, phone) = call(
        &app,
        "POST",
        "/api/v1/wireguard/clients",
        Some(json!({ "name": "iPhone do Lucas" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(phone["address"], "10.14.0.2");
    let id = phone["id"].as_i64().unwrap();

    let uri = format!("/api/v1/wireguard/clients/{id}/config");
    let (status, _, conf) = call(&app, "GET", &uri, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(conf["fileName"], "iPhone-do-Lucas.conf");
    let text = conf["text"].as_str().unwrap();
    assert!(text.contains("Endpoint = casa.example.com:51822"));
    assert!(text.contains("AllowedIPs = 10.14.0.0/24, 192.168.8.0/24"));

    let uri = format!("/api/v1/wireguard/clients/{id}");
    let (status, _, _) = call(&app, "PATCH", &uri, Some(json!({ "enabled": false }))).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, _, body) = call(&app, "GET", "/api/v1/wireguard", None).await;
    assert_eq!(body["clients"][0]["enabled"], false);
    let (status, _, _) = call(&app, "DELETE", &uri, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = call(&app, "DELETE", &uri, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn needs_a_session() {
    let response = without_session(app())
        .oneshot(Request::get("/api/v1/wireguard").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
