#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with the other app job tests
mod support {
    pub mod app_jobs_router;
    pub mod app_jobs_world;
    pub mod app_world_ports;
    pub mod no_session;
}

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use support::app_jobs_router::app;
use support::app_jobs_world::{STORE_COMPOSE, World};
use support::no_session::without_session;
use tower::ServiceExt;

const EDIT: &str = "services:\n  web:\n    image: nginx:2\n    ports: ['8080:80']\n    privileged: true\n";

async fn send(app: &axum::Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn reads_checks_saves_and_resets_the_file() {
    let world = World::new();
    world.install("web");
    let app = app(&world);
    let (status, body) = send(&app, "GET", "/api/v1/apps/web/compose", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["edited"], false);
    assert!(body["yaml"].as_str().unwrap().contains("nginx:1"));

    let check = json!({"yaml": EDIT});
    let (status, body) = send(
        &app,
        "POST",
        "/api/v1/apps/web/compose/check",
        Some(check.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["errors"], json!([]));
    assert_eq!(body["permissions"]["privileged"], true);
    let broken = json!({"yaml": "services: ["});
    let (_, body) = send(&app, "POST", "/api/v1/apps/web/compose/check", Some(broken)).await;
    assert_eq!(body["errors"].as_array().unwrap().len(), 1);
    assert_eq!(body["errors"][0]["code"], "compose_file_broken");
    assert!(body["errors"][0]["params"]["detail"].is_string());

    let (status, body) = send(&app, "PUT", "/api/v1/apps/web/compose", Some(check)).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(body["appId"], "web");
    // Jobs here stay queued, so a reset finds the edit still running.
    *world.original.lock().unwrap() = Some(STORE_COMPOSE.into());
    let (status, _) = send(&app, "DELETE", "/api/v1/apps/web/compose", None).await;
    assert_eq!(status, StatusCode::CONFLICT, "one job per app at a time");
}

#[tokio::test]
async fn rejects_bad_files_and_unknown_apps() {
    let world = World::new();
    world.install("web");
    let app = app(&world);
    let bad = json!({"yaml": "services: {}"});
    let (status, body) = send(&app, "PUT", "/api/v1/apps/web/compose", Some(bad)).await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::BAD_REQUEST, &json!("compose_no_services"))
    );
    let (status, body) = send(&app, "DELETE", "/api/v1/apps/web/compose", None).await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::BAD_REQUEST, &json!("app_compose_not_edited"))
    );
    let (status, _) = send(&app, "GET", "/api/v1/apps/ghost/compose", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn needs_a_session() {
    let world = World::new();
    world.install("web");
    let app = without_session(app(&world));
    for (method, uri) in [
        ("GET", "/api/v1/apps/web/compose"),
        ("DELETE", "/api/v1/apps/web/compose"),
        ("PATCH", "/api/v1/apps/web/settings"),
    ] {
        let (status, body) = send(&app, method, uri, None).await;
        assert_eq!(
            (status, &body["code"]),
            (StatusCode::UNAUTHORIZED, &json!("unauthorized"))
        );
    }
}
