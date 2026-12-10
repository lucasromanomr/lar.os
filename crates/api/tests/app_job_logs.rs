#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with app_jobs.rs, which uses the rest
mod support {
    pub mod app_jobs_router;
    pub mod app_jobs_world;
    pub mod app_world_ports;
}

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use support::app_jobs_router::app;
use support::app_jobs_world::World;
use tower::ServiceExt;

async fn get(app: &axum::Router, uri: &str) -> (StatusCode, String) {
    let res = app
        .clone()
        .oneshot(Request::get(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

async fn json(app: &axum::Router, uri: &str) -> (StatusCode, serde_json::Value) {
    let (status, text) = get(app, uri).await;
    (status, serde_json::from_str(&text).unwrap_or_default())
}

/// Starts a store install and returns its job id; the job stays queued.
async fn start_install(app: &axum::Router) -> u64 {
    let req = Request::post("/api/v1/apps/install")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"storeId":"web"}"#))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::ACCEPTED);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()["jobId"]
        .as_u64()
        .unwrap()
}

/// Runs the jobs the world kept queued.
async fn run_jobs(world: &Arc<World>) {
    let tasks: Vec<_> = world.tasks.lock().unwrap().drain(..).collect();
    for task in tasks {
        task.await;
    }
}

#[tokio::test]
async fn a_job_log_has_its_lines_and_unknown_jobs_are_404() {
    let world = World::new();
    let app = app(&world);
    let id = start_install(&app).await;
    let (status, body) = json(&app, &format!("/api/v1/apps/jobs/{id}/log")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["job"]["appName"], "Web");
    assert_eq!(body["lines"][0]["text"], "Install of Web started");
    assert_eq!(body["lines"][0]["level"], "info");
    assert_eq!(body["lines"][0]["seq"], 1);
    assert!(body["lines"][0]["at"].as_str().unwrap().ends_with('Z'));

    run_jobs(&world).await;
    let (_, body) = json(&app, &format!("/api/v1/apps/jobs/{id}/log")).await;
    let texts: Vec<_> = body["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["text"].as_str().unwrap().to_owned())
        .collect();
    assert!(texts.contains(&"Container web  Started".to_owned()), "{texts:?}");
    assert_eq!(texts.last().unwrap(), "Done");

    let (status, body) = json(&app, "/api/v1/apps/jobs/999/log").await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("not_found"))
    );
    let (status, body) = json(&app, "/api/v1/apps/jobs/abc/log").await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("invalid"))
    );
    let (status, _) = get(&app, "/api/v1/apps/jobs/999/log/stream").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_log_stream_replays_follows_and_ends_with_done() {
    let world = World::new();
    let app = app(&world);
    let id = start_install(&app).await;
    let res = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/apps/jobs/{id}/log/stream"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.headers()["content-type"], "text/event-stream");
    let reader = tokio::spawn(res.into_body().collect());
    run_jobs(&world).await;
    let bytes = reader.await.unwrap().unwrap().to_bytes();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(text.starts_with("event: line\n"), "{text}");
    assert!(text.contains("Container web  Started"), "{text}");
    let done = text.rfind("event: done").unwrap();
    assert!(text[done..].contains("\"phase\":\"done\""), "{text}");
}

#[tokio::test]
async fn presence_lists_ghosts_of_installs() {
    let world = World::new();
    world.install("notes");
    let app = app(&world);
    let id = start_install(&app).await;
    let (status, body) = json(&app, "/api/v1/apps/presence").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["dockerAvailable"], true);
    let notes = &body["apps"][0];
    assert_eq!(
        (notes["appId"].as_str(), notes["ghost"].as_bool()),
        (Some("notes"), Some(false))
    );
    assert_eq!(notes["presence"], "error", "no container left: {notes}");
    let ghost = &body["apps"][1];
    assert_eq!(ghost["appId"], "web");
    assert_eq!(ghost["appName"], "Web");
    assert_eq!(ghost["presence"], "installing");
    assert_eq!(ghost["ghost"], true);
    assert_eq!(ghost["jobId"], id);
    assert_eq!(ghost["jobKind"], "install");
    assert_eq!(ghost["progress"], 0.0);

    run_jobs(&world).await;
    let (_, body) = json(&app, "/api/v1/apps/presence").await;
    let web = body["apps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["appId"] == "web")
        .unwrap();
    assert_eq!(web["ghost"], false);
    assert_eq!(web["jobId"], serde_json::Value::Null);
}

#[tokio::test]
async fn the_event_stream_carries_presence() {
    let world = World::new();
    let app = app(&world);
    let res = app
        .clone()
        .oneshot(Request::get("/api/v1/apps/events").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let mut body = res.into_body();
    start_install(&app).await;
    let mut text = String::new();
    while !text.contains("event: presence") {
        let frame = body.frame().await.unwrap().unwrap().into_data().unwrap();
        text.push_str(std::str::from_utf8(&frame).unwrap());
    }
    assert!(text.starts_with("event: job\n"), "{text}");
    let presence = &text[text.find("event: presence").unwrap()..];
    assert!(presence.contains("\"appId\":\"web\""), "{presence}");
    assert!(presence.contains("\"presence\":\"installing\""), "{presence}");
    assert!(presence.contains("\"ghost\":true"), "{presence}");
}
