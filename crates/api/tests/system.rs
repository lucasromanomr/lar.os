#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::system::{self, SystemState};
use lar_application::system::GetSystemSummary;
use lar_domain::DomainError;
use lar_domain::system::{LoadAverage, Memory, SystemProbe, SystemSummary};
use tower::ServiceExt;

struct Fixed(Result<SystemSummary, &'static str>);

#[async_trait]
impl SystemProbe for Fixed {
    async fn summary(&self) -> Result<SystemSummary, DomainError> {
        self.0.clone().map_err(DomainError::Unavailable)
    }
}

fn app(probe: Fixed) -> axum::Router {
    let state = SystemState {
        get_summary: GetSystemSummary::new(Arc::new(probe)),
    };
    axum::Router::new().nest("/api/v1/system", system::routes(state))
}

async fn get(app: axum::Router, uri: &str) -> (StatusCode, serde_json::Value) {
    let res = app
        .oneshot(Request::get(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    )
}

#[tokio::test]
async fn summary_returns_camel_case_json() {
    let summary = SystemSummary {
        hostname: "pi5".into(),
        uptime: Duration::from_secs(90),
        load: LoadAverage {
            one: 1.0,
            five: 0.5,
            fifteen: 0.25,
        },
        memory: Memory {
            total_bytes: 100,
            available_bytes: 40,
        },
    };
    let (status, json) = get(app(Fixed(Ok(summary))), "/api/v1/system/summary").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["hostname"], "pi5");
    assert_eq!(json["uptimeSeconds"], 90);
    assert_eq!(json["memoryUsedBytes"], 60);
}

#[tokio::test]
async fn unavailable_probe_maps_to_503() {
    let (status, json) = get(app(Fixed(Err("procfs"))), "/api/v1/system/summary").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(json["error"].as_str().unwrap().contains("procfs"));
}
