#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with app_jobs.rs, which uses the rest
mod support {
    pub mod app_jobs_world;
}

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::apps::{self, AppJobsState};
use lar_application::apps::{
    CheckUpdates, ConvertCustomApp, InstallCustomApp, InstallStoreApp, ListJobs, PlanInstall, RemoveApp,
    RollbackApp, UpdateApp, WatchAppEvents,
};
use serde_json::{Value, json};
use support::app_jobs_world::World;
use tower::ServiceExt;

fn app(world: &Arc<World>) -> axum::Router {
    let rt = world.runtime();
    let state = AppJobsState {
        plan: PlanInstall::new(rt.clone()),
        install: InstallStoreApp::new(rt.clone()),
        custom: InstallCustomApp::new(rt.clone()),
        convert: ConvertCustomApp::new(rt.clone(), world.clone()),
        update: UpdateApp::new(rt.clone()),
        rollback: RollbackApp::new(rt.clone()),
        remove: RemoveApp::new(rt.clone()),
        jobs: ListJobs::new(rt.board.clone()),
        updates: Arc::new(CheckUpdates::new(rt)),
        events: WatchAppEvents::new(world.clone(), world.clone()),
    };
    axum::Router::new().nest("/api/v1/apps", apps::job_routes(state))
}

async fn convert(body: Value) -> (StatusCode, Value) {
    let req = Request::post("/api/v1/apps/custom/convert")
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let res = app(&World::new()).oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn converts_docker_run_with_a_preview() {
    let (status, body) = convert(json!({"kind": "dockerRun", "command": "docker run busybox"})).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["compose"].as_str().unwrap().contains("privileged"));
    assert_eq!(body["warnings"], json!(["--rm is ignored"]));
    assert_eq!(body["preview"]["appId"], "demo");
    assert_eq!(body["preview"]["permissions"]["elevated"], true);
    assert_eq!(body["preview"]["ports"][0]["hostPort"], 9000);
    assert_eq!(body["preview"]["webPort"], 9000);
}

#[tokio::test]
async fn converts_links_forms_and_pasted_files() {
    let (status, body) = convert(json!({"kind": "url", "url": "https://example.com/app.yml"})).await;
    assert_eq!(
        (status, &body["preview"]["appId"]),
        (StatusCode::OK, &json!("web"))
    );
    let form = json!({"kind": "form", "form": {"name": "notes", "image": "nginx", "ports": [{"host": 81, "container": 80}]}});
    let (status, body) = convert(form).await;
    assert_eq!(
        (status, &body["preview"]["appId"]),
        (StatusCode::OK, &json!("notes"))
    );
    let pasted = json!({"kind": "compose", "compose": "services:\n  pad:\n    image: x\n"});
    let (status, body) = convert(pasted).await;
    assert_eq!(
        (status, &body["preview"]["name"]),
        (StatusCode::OK, &json!("Pad"))
    );
}

#[tokio::test]
async fn rejects_bad_sources() {
    for bad in [
        json!({"kind": "url", "url": "http://example.com/app.yml"}),
        json!({"kind": "dockerRun", "command": "docker run --bogus x"}),
        json!({"kind": "compose", "compose": "services: ["}),
    ] {
        let (status, body) = convert(bad).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["code"], "invalid");
    }
    let (status, _) = convert(json!({"kind": "url", "url": "https://example.com/missing.yml"})).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let (status, _) = convert(json!({"kind": "ftp"})).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}
