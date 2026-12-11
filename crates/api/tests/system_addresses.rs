#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

//! `GET /api/v1/system/addresses`, mounted alone with fake ports.

mod support {
    pub mod history;
    pub mod journal;
    pub mod server_addresses;
}

use std::sync::Arc;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::system::{self, SystemState};
use lar_application::system::{GetSystemMetrics, GetSystemSummary, ListProcesses};
use lar_domain::DomainError;
use lar_domain::system::{
    MetricsProbe, ProcessInfo, ProcessProbe, SystemMetrics, SystemProbe, SystemSummary,
};
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;

/// The other probes of the feature; this route never reads them.
struct Unused;

#[async_trait]
impl SystemProbe for Unused {
    async fn summary(&self) -> Result<SystemSummary, DomainError> {
        Err(DomainError::Unavailable("unused"))
    }
}

#[async_trait]
impl MetricsProbe for Unused {
    async fn metrics(&self) -> Result<SystemMetrics, DomainError> {
        Err(DomainError::Unavailable("unused"))
    }
}

#[async_trait]
impl ProcessProbe for Unused {
    async fn processes(&self) -> Result<Vec<ProcessInfo>, DomainError> {
        Err(DomainError::Unavailable("unused"))
    }
}

fn app(ips: Result<Vec<&str>, &'static str>) -> axum::Router {
    let state = SystemState {
        get_summary: GetSystemSummary::new(Arc::new(Unused)),
        get_metrics: GetSystemMetrics::new(Arc::new(Unused)),
        list_processes: ListProcesses::new(Arc::new(Unused)),
        get_history: support::history::get_history(),
        get_addresses: support::server_addresses::get_addresses(ips),
        read_journal: support::journal::read_journal(),
        restart_server: support::journal::restart_server(),
        restart_delay: std::time::Duration::ZERO,
        shutdown: CancellationToken::new(),
        trial: false,
    };
    axum::Router::new().nest("/api/v1/system", system::routes(state))
}

async fn get(app: axum::Router) -> (StatusCode, serde_json::Value) {
    let res = app
        .oneshot(
            Request::get("/api/v1/system/addresses")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn lists_names_and_ips_without_loopback() {
    let (status, json) = get(app(Ok(vec![
        "127.0.0.1",
        "192.168.8.181",
        "100.101.102.103",
        "::1",
        "fd7a:115c:a1e0::1",
    ])))
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["hostname"], "LarPi");
    assert_eq!(
        json["names"],
        serde_json::json!(["larpi", "larpi.local", "larpi.tail1.ts.net"])
    );
    assert_eq!(
        json["ips"],
        serde_json::json!(["100.101.102.103", "192.168.8.181", "fd7a:115c:a1e0::1"])
    );
}

#[tokio::test]
async fn unreadable_interfaces_map_to_503() {
    let (status, json) = get(app(Err("interfaces"))).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(json["code"], "unavailable");
}
