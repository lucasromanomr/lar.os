#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with the other tests
mod support {
    pub mod no_session;
}

use std::net::IpAddr;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::network::{DnsState, dns_routes};
use lar_application::network::{GetDns, SetDns};
use lar_domain::DomainError;
use lar_domain::network::{DnsProbe, DnsSettings, DnsState as Machine};
use serde_json::{Value, json};
use support::no_session::without_session;
use tower::ServiceExt;

/// The machine's DNS in memory; the router's server is in use until something is set.
struct Dns(Mutex<Machine>);

#[async_trait]
impl DnsSettings for Dns {
    async fn read(&self) -> Result<Machine, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn write(&self, servers: &[IpAddr]) -> Result<(), DomainError> {
        let mut m = self.0.lock().unwrap();
        m.configured = servers.to_vec();
        m.in_use = if servers.is_empty() {
            vec!["192.168.8.1".parse().unwrap()]
        } else {
            servers.to_vec()
        };
        Ok(())
    }
}

/// Every server answers except `192.168.8.9`.
struct Probe;

#[async_trait]
impl DnsProbe for Probe {
    async fn answers(&self, server: IpAddr) -> bool {
        server.to_string() != "192.168.8.9"
    }
}

fn app() -> (Router, Arc<Dns>) {
    let dns = Arc::new(Dns(Mutex::new(Machine {
        configured: Vec::new(),
        in_use: vec!["192.168.8.1".parse().unwrap()],
    })));
    let state = DnsState {
        get: GetDns::new(dns.clone()),
        set: SetDns::new(dns.clone(), Arc::new(Probe)),
    };
    (Router::new().nest("/api/v1/network", dns_routes(state)), dns)
}

async fn call(app: Router, method: &str, body: Option<Value>) -> (StatusCode, Value) {
    let request = Request::builder().method(method).uri("/api/v1/network/dns");
    let request = match body {
        Some(b) => request
            .header("content-type", "application/json")
            .body(Body::from(b.to_string())),
        None => request.body(Body::empty()),
    };
    let response = app.oneshot(request.unwrap()).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn shows_the_router_by_default() {
    let (status, body) = call(app().0, "GET", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({ "provider": "router", "servers": [], "inUse": ["192.168.8.1"] })
    );
}

#[tokio::test]
async fn switches_to_a_preset_and_back() {
    let (app, _) = app();
    let (status, body) = call(app.clone(), "PUT", Some(json!({ "provider": "cloudflare" }))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["provider"], "cloudflare");
    assert_eq!(body["servers"][0], "1.1.1.1");
    let (_, body) = call(app, "PUT", Some(json!({ "provider": "router" }))).await;
    assert_eq!(body["provider"], "router");
}

#[tokio::test]
async fn takes_a_custom_list() {
    let (app, dns) = app();
    let (status, body) = call(
        app,
        "PUT",
        Some(json!({ "provider": "custom", "servers": [" 192.168.8.2 ", "9.9.9.9"] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["provider"], "custom");
    assert_eq!(dns.0.lock().unwrap().configured.len(), 2);
}

#[tokio::test]
async fn refuses_bad_or_silent_servers_with_their_codes() {
    let (app, dns) = app();
    let (status, body) = call(
        app.clone(),
        "PUT",
        Some(json!({ "provider": "custom", "servers": ["nope"] })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "dns_server_invalid");
    assert_eq!(body["params"]["server"], "nope");
    let (status, body) = call(
        app.clone(),
        "PUT",
        Some(json!({ "provider": "custom", "servers": [] })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "dns_server_count");
    let (status, body) = call(
        app,
        "PUT",
        Some(json!({ "provider": "custom", "servers": ["192.168.8.9"] })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "dns_server_not_answering");
    assert!(dns.0.lock().unwrap().configured.is_empty());
}

#[tokio::test]
async fn needs_a_session() {
    let response = without_session(app().0)
        .oneshot(Request::get("/api/v1/network/dns").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
