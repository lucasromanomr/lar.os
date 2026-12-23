#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

mod support {
    pub mod no_session;
}

#[path = "support/apps_read_state.rs"]
mod apps_read_state;

use apps_read_state::app_with;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_domain::auth::{Role, User, Username};
use tower::ServiceExt;

async fn send(app: &axum::Router, method: &str, uri: &str) -> (StatusCode, String, serde_json::Value) {
    let res = app
        .clone()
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
    let kind = res
        .headers()
        .get("content-type")
        .map(|v| v.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::String(
        String::from_utf8_lossy(&bytes).into_owned(),
    ));
    (status, kind, json)
}

#[tokio::test]
async fn lists_apps_and_loose_containers() {
    let (app, _) = app_with(true);
    let (status, _, json) = send(&app, "GET", "/api/v1/apps").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["dockerAvailable"], true);
    let a = &json["apps"][0];
    assert_eq!(a["id"], "jellyfin");
    assert_eq!(a["status"], "running");
    assert_eq!(a["presence"], "running");
    assert_eq!(a["progress"], serde_json::Value::Null);
    assert_eq!(a["webPort"], 8097);
    assert_eq!(a["webScheme"], "https");
    assert_eq!(a["source"]["kind"], "store");
    assert_eq!(a["source"]["storeId"], "jellyfin");
    assert_eq!(a["installedAt"], "2025-12-06T05:46:40Z");
    assert_eq!(a["containers"][0]["ports"][0]["hostPort"], 8097);
    assert_eq!(json["otherContainers"][0]["name"], "portainer");
}

#[tokio::test]
async fn list_survives_docker_being_down() {
    let (app, _) = app_with(false);
    let (status, _, json) = send(&app, "GET", "/api/v1/apps").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["dockerAvailable"], false);
    assert_eq!(json["apps"][0]["status"], "unknown");
    assert_eq!(json["apps"][0]["presence"], "unknown");
}

#[tokio::test]
async fn downloads_logs_as_a_text_file() {
    let (app, _) = app_with(true);
    let res = app
        .clone()
        .oneshot(
            Request::get("/api/v1/apps/jellyfin/logs/download?tail=20000")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["content-type"], "text/plain; charset=utf-8");
    let disposition = res.headers()["content-disposition"].to_str().unwrap().to_owned();
    assert!(
        disposition.starts_with("attachment; filename=\"jellyfin-logs-") && disposition.ends_with("Z.txt\""),
        "{disposition}"
    );
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(body, "jellyfin | started\njellyfin | warn: slow disk\n");

    let (_, _, json) = send(&app, "GET", "/api/v1/apps/jellyfin/logs/download?service=db").await;
    assert_eq!(json, serde_json::Value::String(String::new()));
    for (uri, code) in [
        (
            "/api/v1/apps/jellyfin/logs/download?tail=0",
            StatusCode::BAD_REQUEST,
        ),
        (
            "/api/v1/apps/jellyfin/logs/download?tail=100001",
            StatusCode::BAD_REQUEST,
        ),
        (
            "/api/v1/apps/jellyfin/logs/download?tail=x",
            StatusCode::BAD_REQUEST,
        ),
        ("/api/v1/apps/nope/logs/download", StatusCode::NOT_FOUND),
    ] {
        let (status, _, json) = send(&app, "GET", uri).await;
        assert_eq!(status, code, "{uri}");
        assert!(json["code"].is_string(), "{uri}");
    }
    let (down, _) = app_with(false);
    let (status, _, json) = send(&down, "GET", "/api/v1/apps/jellyfin/logs/download").await;
    assert_eq!(
        (status, json["code"].as_str()),
        (StatusCode::SERVICE_UNAVAILABLE, Some("unavailable"))
    );
}

#[tokio::test]
async fn controls_an_app() {
    let (app, engine) = app_with(true);
    let (status, _, _) = send(&app, "POST", "/api/v1/apps/jellyfin/restart").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(*engine.calls.lock().unwrap(), ["Restart lar-jellyfin"]);
}

#[tokio::test]
async fn control_rejects_bad_input() {
    let (app, _) = app_with(true);
    for (uri, code) in [
        ("/api/v1/apps/jellyfin/explode", StatusCode::BAD_REQUEST),
        ("/api/v1/apps/Bad_Id/start", StatusCode::BAD_REQUEST),
        ("/api/v1/apps/unknown/start", StatusCode::NOT_FOUND),
    ] {
        let (status, _, json) = send(&app, "POST", uri).await;
        assert_eq!(status, code, "{uri}");
        assert!(json["code"].is_string(), "{uri}: {json}");
    }
    let (app, _) = app_with(false);
    let (status, _, json) = send(&app, "POST", "/api/v1/apps/jellyfin/stop").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(json["code"], "unavailable");
}

#[tokio::test]
async fn logs_as_json_and_as_events() {
    let (app, _) = app_with(true);
    let (status, _, json) = send(&app, "GET", "/api/v1/apps/jellyfin/logs?tail=50").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json[0]["text"], "started");
    assert_eq!(json[1]["source"], "stderr");

    let (status, kind, body) = send(&app, "GET", "/api/v1/apps/jellyfin/logs?follow=true").await;
    assert_eq!(status, StatusCode::OK);
    assert!(kind.starts_with("text/event-stream"), "{kind}");
    let body = body.as_str().unwrap();
    assert!(body.contains("event: log"), "{body}");
    assert!(body.contains("\"text\":\"warn: slow disk\""), "{body}");
}

#[tokio::test]
async fn logs_reject_bad_query() {
    let (app, _) = app_with(true);
    for uri in [
        "/api/v1/apps/jellyfin/logs?tail=0",
        "/api/v1/apps/jellyfin/logs?tail=abc",
        "/api/v1/apps/jellyfin/logs?tail=5001",
        "/api/v1/apps/jellyfin/logs?follow=maybe",
    ] {
        let (status, _, json) = send(&app, "GET", uri).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(json["code"], "invalid");
    }
}

#[tokio::test]
async fn stats_sum_containers() {
    let (app, _) = app_with(true);
    let (status, _, json) = send(&app, "GET", "/api/v1/apps/jellyfin/stats").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["cpuPercent"], 12.5);
    assert_eq!(json["memoryBytes"], 300);
    assert_eq!(json["containers"][0]["memoryLimitBytes"], 8000);
    assert_eq!(json["network"]["rxBytes"], 5_000);
    assert_eq!(json["containers"][0]["network"]["txBytes"], 700);
}

#[tokio::test]
async fn framing_reads_the_page_headers() {
    let (app, _) = app_with(true);
    let (status, _, json) = send(&app, "GET", "/api/v1/apps/jellyfin/framing").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["framing"], "blocked");
    let (status, _, _) = send(&app, "GET", "/api/v1/apps/nope/framing").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn frame_uses_the_apps_own_address_for_https_pages() {
    let (app, _) = app_with(true);
    let frame = |id: &str| {
        Request::builder()
            .method("POST")
            .uri(format!("/api/v1/apps/{id}/frame"))
            .header("content-type", "application/json")
            .body(Body::from(r#"{"secure":true}"#))
            .unwrap()
    };
    let res = app.clone().oneshot(frame("jellyfin")).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&body[..], br#"{"port":null}"#);
    let res = app.clone().oneshot(frame("nope")).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn usage_lists_every_app() {
    let (app, _) = app_with(true);
    let (status, _, json) = send(&app, "GET", "/api/v1/apps/usage").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json[0]["id"], "jellyfin");
    assert_eq!(json[0]["usage"]["network"]["rxBytes"], 5_000);
}

#[tokio::test]
async fn usage_without_docker_is_unavailable() {
    let (app, _) = app_with(false);
    let (status, _, json) = send(&app, "GET", "/api/v1/apps/usage").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(json["code"], "unavailable");
}

#[tokio::test]
async fn every_route_needs_a_session() {
    let (routes, engine) = app_with(true);
    let app = support::no_session::without_session(routes);
    for (method, uri) in [
        ("GET", "/api/v1/apps"),
        ("POST", "/api/v1/apps/jellyfin/start"),
        ("POST", "/api/v1/apps/jellyfin/stop"),
        ("POST", "/api/v1/apps/jellyfin/restart"),
        ("GET", "/api/v1/apps/jellyfin/logs?tail=50"),
        ("GET", "/api/v1/apps/jellyfin/logs?follow=true"),
        ("GET", "/api/v1/apps/jellyfin/stats"),
        ("GET", "/api/v1/apps/jellyfin/framing"),
        ("GET", "/api/v1/apps/jellyfin/dependencies"),
        ("PUT", "/api/v1/apps/jellyfin/dependencies"),
        ("POST", "/api/v1/apps/jellyfin/frame"),
        ("GET", "/api/v1/apps/usage"),
        ("GET", "/api/v1/apps/jellyfin/logs/download"),
    ] {
        let (status, _, json) = send(&app, method, uri).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        assert_eq!(json["code"], "unauthorized");
    }
    assert!(
        engine.calls.lock().unwrap().is_empty(),
        "the engine was never reached"
    );
}

#[tokio::test]
async fn members_only_see_the_apps_granted_to_them() {
    let (app, _) = app_with(true);
    let as_user = |role| {
        let mut req = Request::get("/api/v1/apps").body(Body::empty()).unwrap();
        req.extensions_mut().insert(User {
            id: 2,
            username: Username::parse("ana").unwrap(),
            role,
        });
        app.clone().oneshot(req)
    };
    let body = |res: axum::response::Response| async {
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()
    };
    let admin = body(as_user(Role::Admin).await.unwrap()).await;
    assert_eq!(admin["apps"].as_array().unwrap().len(), 1);
    let member = body(as_user(Role::Member).await.unwrap()).await;
    assert_eq!(member["apps"].as_array().unwrap().len(), 0);
    assert_eq!(member["otherContainers"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn reads_and_validates_startup_dependencies_without_invoking_docker() {
    let (app, engine) = app_with(true);
    let path = "/api/v1/apps/jellyfin/dependencies";
    let (status, _, body) = send(&app, "GET", path).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, serde_json::json!({"links": [], "waitingFor": null}));
    let request = Request::builder()
        .method("PUT")
        .uri(path)
        .header("content-type", "application/json")
        .body(Body::from(
            r#"[{"id":"jellyfin","required":true,"approved":true}]"#,
        ))
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert!(engine.calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn selects_one_installed_app_without_unrelated_containers() {
    let (app, _) = app_with(true);
    let (status, _, body) = send(&app, "GET", "/api/v1/apps?id=jellyfin").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["apps"].as_array().unwrap().len(), 1);
    assert_eq!(body["apps"][0]["id"], "jellyfin");
    assert_eq!(body["otherContainers"], serde_json::json!([]));
    let (status, _, _) = send(&app, "GET", "/api/v1/apps?id=missing-app").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
