#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

mod support {
    pub mod history;
    pub mod journal;
    pub mod server_addresses;
}

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::system::{self, SystemState};
use lar_application::system::{GetSystemMetrics, GetSystemSummary, ListProcesses};
use lar_domain::DomainError;
use lar_domain::system::{
    CpuUsage, DiskUsage, LoadAverage, Memory, MemoryUsage, MetricsProbe, NetworkRate, ProcessInfo,
    ProcessProbe, SystemMetrics, SystemProbe, SystemSummary,
};
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;

struct Fixed(Result<SystemSummary, &'static str>);

#[async_trait]
impl SystemProbe for Fixed {
    async fn summary(&self) -> Result<SystemSummary, DomainError> {
        self.0.clone().map_err(DomainError::Unavailable)
    }
}

struct FakeMetrics;

#[async_trait]
impl MetricsProbe for FakeMetrics {
    async fn metrics(&self) -> Result<SystemMetrics, DomainError> {
        Ok(SystemMetrics {
            cpu: CpuUsage {
                total_percent: 12.5,
                per_core_percent: vec![10.0, 15.0],
            },
            memory: MemoryUsage {
                total_bytes: 8_000_000_000,
                used_bytes: 2_000_000_000,
                swap_total_bytes: 0,
                swap_used_bytes: 0,
            },
            disks: vec![DiskUsage {
                mount_point: "/".into(),
                device: "/dev/nvme0n1p2".into(),
                fs_type: "ext4".into(),
                total_bytes: 500,
                used_bytes: 100,
            }],
            network: vec![NetworkRate {
                interface: "eth0".into(),
                rx_bytes_per_sec: 1000,
                tx_bytes_per_sec: 50,
            }],
            temperature_celsius: Some(48.5),
        })
    }
}

struct FakeProcesses;

#[async_trait]
impl ProcessProbe for FakeProcesses {
    async fn processes(&self) -> Result<Vec<ProcessInfo>, DomainError> {
        Ok([(1, 0.5, 900), (2, 30.0, 100), (3, 2.0, 500)]
            .into_iter()
            .map(|(pid, cpu_percent, memory_bytes)| ProcessInfo {
                pid,
                name: format!("p{pid}"),
                user: "root".into(),
                cpu_percent,
                memory_bytes,
                command: format!("/bin/p{pid} --flag"),
            })
            .collect())
    }
}

fn app(probe: Fixed) -> axum::Router {
    app_with_shutdown(probe, CancellationToken::new())
}

fn app_with_shutdown(probe: Fixed, shutdown: CancellationToken) -> axum::Router {
    let state = SystemState {
        get_summary: GetSystemSummary::new(Arc::new(probe)),
        get_metrics: GetSystemMetrics::new(Arc::new(FakeMetrics)),
        list_processes: ListProcesses::new(Arc::new(FakeProcesses)),
        get_history: support::history::get_history(),
        get_addresses: support::server_addresses::get_addresses(Ok(Vec::new())),
        read_journal: support::journal::read_journal(),
        restart_server: support::journal::restart_server(),
        restart_delay: std::time::Duration::ZERO,
        shutdown,
        trial: false,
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

fn ok_app() -> axum::Router {
    app(Fixed(Err("procfs")))
}

fn pids(json: &serde_json::Value) -> Vec<u64> {
    json.as_array()
        .unwrap()
        .iter()
        .map(|p| p["pid"].as_u64().unwrap())
        .collect()
}

#[tokio::test]
async fn metrics_returns_camel_case_json() {
    let (status, json) = get(ok_app(), "/api/v1/system/metrics").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["cpu"]["totalPercent"], 12.5);
    assert_eq!(json["cpu"]["perCorePercent"][1], 15.0);
    assert_eq!(json["memory"]["usedBytes"], 2_000_000_000u64);
    assert_eq!(json["memory"]["swapTotalBytes"], 0);
    assert_eq!(json["disks"][0]["mountPoint"], "/");
    assert_eq!(json["disks"][0]["fsType"], "ext4");
    assert_eq!(json["network"][0]["rxBytesPerSec"], 1000);
    assert_eq!(json["temperatureCelsius"], 48.5);
}

#[tokio::test]
async fn processes_sort_and_limit() {
    let (status, json) = get(ok_app(), "/api/v1/system/processes").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(pids(&json), [2, 3, 1]);
    assert_eq!(json[0]["cpuPercent"], 30.0);
    assert_eq!(json[0]["memoryBytes"], 100);
    assert_eq!(json[0]["command"], "/bin/p2 --flag");

    let (_, json) = get(ok_app(), "/api/v1/system/processes?sort=memory&limit=2").await;
    assert_eq!(pids(&json), [1, 3]);
}

#[tokio::test]
async fn processes_reject_bad_query() {
    for uri in [
        "/api/v1/system/processes?sort=name",
        "/api/v1/system/processes?limit=0",
        "/api/v1/system/processes?limit=501",
        "/api/v1/system/processes?limit=abc",
        "/api/v1/system/processes?limit=1&limit=2",
    ] {
        let (status, json) = get(ok_app(), uri).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(json["code"], "invalid", "{uri}");
    }
}

#[tokio::test]
async fn stream_sends_metrics_events() {
    let res = ok_app()
        .oneshot(Request::get("/api/v1/system/stream").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(
        res.headers()["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/event-stream")
    );
    // The first event goes out at once; the stream itself never ends.
    let mut body = res.into_body();
    let frame = body.frame().await.unwrap().unwrap().into_data().unwrap();
    let text = std::str::from_utf8(&frame).unwrap();
    assert!(text.starts_with("event: metrics\n"), "{text}");
    assert!(text.contains("\"totalPercent\":12.5"), "{text}");
}

#[tokio::test]
async fn stream_ends_on_shutdown() {
    let shutdown = CancellationToken::new();
    let res = app_with_shutdown(Fixed(Err("procfs")), shutdown.clone())
        .oneshot(Request::get("/api/v1/system/stream").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let mut body = res.into_body();
    assert!(body.frame().await.unwrap().is_ok());
    shutdown.cancel();
    let rest = tokio::time::timeout(Duration::from_secs(5), body.collect()).await;
    assert!(rest.is_ok(), "stream kept running after shutdown");
}

#[tokio::test]
async fn logs_returns_the_journal_entries() {
    let (status, json) = get(
        app(Fixed(Err("unused"))),
        "/api/v1/system/logs?source=kernel&tail=50",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json[0]["at"], "2025-12-11T00:00:00Z");
    assert_eq!(json[0]["priority"], "info");
    assert_eq!(json[1]["priority"], "error");
    assert_eq!(json[1]["identifier"], "lar");
    assert_eq!(json[1]["message"], "docker is not answering");
    assert_eq!(json[1]["target"], "lar::docker");
    assert_eq!(json[1]["fields"][0]["key"], "retry");
    assert_eq!(json[1]["fields"][0]["value"], "true");
}

#[tokio::test]
async fn logs_rejects_bad_queries() {
    for uri in [
        "/api/v1/system/logs?source=secrets",
        "/api/v1/system/logs?tail=0",
        "/api/v1/system/logs?tail=lots",
        "/api/v1/system/logs?follow=maybe",
    ] {
        let (status, json) = get(app(Fixed(Err("unused"))), uri).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(json["code"], "invalid", "{uri}");
    }
}

#[tokio::test]
async fn following_logs_streams_entry_events() {
    let res = app(Fixed(Err("unused")))
        .oneshot(
            Request::get("/api/v1/system/logs?follow=true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    assert_eq!(text.matches("event: entry").count(), 2);
}

#[tokio::test]
async fn restart_answers_accepted_then_restarts() {
    use std::sync::atomic::Ordering;
    let restarts = Arc::new(support::journal::CountRestarts::default());
    let state = SystemState {
        get_summary: GetSystemSummary::new(Arc::new(Fixed(Err("unused")))),
        get_metrics: GetSystemMetrics::new(Arc::new(FakeMetrics)),
        list_processes: ListProcesses::new(Arc::new(FakeProcesses)),
        get_history: support::history::get_history(),
        get_addresses: support::server_addresses::get_addresses(Ok(Vec::new())),
        read_journal: support::journal::read_journal(),
        restart_server: lar_application::system::RestartServer::new(restarts.clone()),
        restart_delay: Duration::ZERO,
        shutdown: CancellationToken::new(),
        trial: false,
    };
    let res = axum::Router::new()
        .nest("/api/v1/system", system::routes(state))
        .oneshot(
            Request::post("/api/v1/system/restart")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::ACCEPTED);
    for _ in 0..100 {
        if restarts.0.load(Ordering::SeqCst) == 1 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the restart never ran");
}

#[tokio::test]
async fn history_answers_buckets_of_the_range() {
    let (status, json) = get(app(Fixed(Err("unused"))), "/api/v1/system/history?range=day").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["range"], "day");
    assert_eq!(json["bucketSeconds"], 300);
    assert_eq!(json["points"][1]["cpuPercent"], 20.0);
    assert_eq!(json["points"][0]["larMemoryBytes"], 30_000_000);
    assert!(json["points"][0]["temperatureCelsius"].is_null());
}

#[tokio::test]
async fn history_rejects_unknown_ranges() {
    let (status, json) = get(app(Fixed(Err("unused"))), "/api/v1/system/history?range=year").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["code"], "history_range_invalid");
}
