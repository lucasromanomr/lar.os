#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

mod support {
    pub mod app_jobs_router;
    pub mod app_jobs_world;
    pub mod app_world_ports;
}

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use support::app_jobs_router::app;
use support::app_jobs_world::{STORE_COMPOSE, World};
use tower::ServiceExt;

async fn send(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: Option<serde_json::Value>,
) -> (StatusCode, serde_json::Value) {
    let req = Request::builder().method(method).uri(uri);
    let req = match body {
        Some(json) => req
            .header("content-type", "application/json")
            .body(Body::from(json.to_string())),
        None => req.body(Body::empty()),
    };
    let res = app.clone().oneshot(req.unwrap()).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    )
}

#[tokio::test]
async fn plans_a_store_install_with_port_conflicts() {
    let world = World::new();
    world.taken.lock().unwrap().insert(8080);
    let (status, body) = send(&app(&world), "GET", "/api/v1/apps/plan?storeId=web", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["appId"], "web");
    assert_eq!(body["supported"], true);
    assert_eq!(body["permissions"]["elevated"], false);
    let port = &body["ports"][0];
    assert_eq!(
        (port["port"].as_u64(), port["hostPort"].as_u64()),
        (Some(8080), Some(8080))
    );
    assert_eq!(
        (port["inUse"].as_bool(), port["suggestion"].as_u64()),
        (Some(true), Some(8081))
    );
    assert_eq!(
        body["notes"],
        serde_json::json!({"en": "Password: `admin`", "ptBr": "Senha: `admin`"})
    );
    assert_eq!(
        body["env"],
        serde_json::json!([
            {"services": ["web"], "name": "TOKEN", "value": "", "need": "missing", "description": null},
            {"services": ["web"], "name": "MODE", "value": "fast", "need": "set", "description": null},
        ])
    );
}

#[tokio::test]
async fn install_cost_reports_unknown_values_without_inventing_a_download() {
    let app = app(&World::new());
    let (status, body) = send(&app, "GET", "/api/v1/apps/web/install-cost", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        serde_json::json!({
            "arch": "arm64", "downloadBytes": null, "cachedBytes": null, "freeBytes": null
        })
    );
    let (status, _) = send(&app, "GET", "/api/v1/apps/unknown/install-cost", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn plan_rejects_missing_or_unknown_apps() {
    let app = app(&World::new());
    let (status, body) = send(&app, "GET", "/api/v1/apps/plan", None).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("invalid"))
    );
    let (status, _) = send(&app, "GET", "/api/v1/apps/plan?storeId=nope", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn an_incompatible_store_image_is_reported_before_a_job_is_queued() {
    let world = World::new();
    *world.image_platforms.lock().unwrap() = vec!["linux/amd64".into()];
    let (status, body) = send(
        &app(&world),
        "POST",
        "/api/v1/apps/install",
        Some(serde_json::json!({"storeId": "web"})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["code"], "app_image_platform_unsupported");
    assert_eq!(
        body["params"],
        serde_json::json!({"image": "nginx:1", "platform": "linux/arm64"})
    );
    assert!(world.tasks.lock().unwrap().is_empty());
}

#[tokio::test]
async fn installs_a_store_app_as_a_job() {
    let world = World::new();
    world.taken.lock().unwrap().insert(8080);
    let app = app(&world);
    let (status, body) = send(
        &app,
        "POST",
        "/api/v1/apps/install",
        Some(serde_json::json!({"storeId": "web"})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");

    let bad_env = serde_json::json!({"storeId": "web", "ports": {"8080": 8090},
        "env": [{"service": "db", "name": "TOKEN", "value": "x"}]});
    let (status, body) = send(&app, "POST", "/api/v1/apps/install", Some(bad_env)).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("app_service_unknown"))
    );

    let moved = serde_json::json!({"storeId": "web", "ports": {"8080": 8090},
        "env": [{"service": "web", "name": "TOKEN", "value": "abc"}]});
    let (status, body) = send(&app, "POST", "/api/v1/apps/install", Some(moved)).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    let saved = world.settings.lock().unwrap().overrides.env.clone();
    assert_eq!(
        (saved[0].name.as_str(), saved[0].value.as_str()),
        ("TOKEN", "abc")
    );
    assert_eq!(body["appId"], "web");
    assert!(body["jobId"].is_u64());

    let (status, jobs) = send(&app, "GET", "/api/v1/apps/jobs", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(jobs[0]["kind"], "install");
    assert_eq!(jobs[0]["phase"], "queued");
    assert_eq!(world.tasks.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn installs_a_custom_app_and_checks_its_fields() {
    let app = app(&World::new());
    let body = |name: &str, compose: &str| {
        Some(serde_json::json!({"id": "notes", "name": name, "webPort": 8080, "compose": compose}))
    };
    let (status, _) = send(&app, "POST", "/api/v1/apps/custom", body("Notes", STORE_COMPOSE)).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let (status, _) = send(&app, "POST", "/api/v1/apps/custom", body(" ", STORE_COMPOSE)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = send(&app, "POST", "/api/v1/apps/custom", body("Notes", "services: 3")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn updates_rolls_back_and_removes_installed_apps() {
    let world = World::new();
    world.install("notes");
    let app = app(&world);
    let (status, _) = send(&app, "POST", "/api/v1/apps/ghost/update", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(&app, "POST", "/api/v1/apps/notes/rollback", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "no previous version yet");

    let (status, _) = send(&app, "POST", "/api/v1/apps/notes/update", None).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let (status, body) = send(&app, "DELETE", "/api/v1/apps/notes", None).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("app_busy")),
        "one job per app"
    );
}

#[tokio::test]
async fn remove_reads_the_delete_data_flag() {
    let world = World::new();
    world.install("notes");
    let app = app(&world);
    let (status, _) = send(&app, "DELETE", "/api/v1/apps/notes?deleteData=maybe", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, body) = send(&app, "DELETE", "/api/v1/apps/notes?deleteData=true", None).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
}

#[tokio::test]
async fn lists_updates_from_the_last_check() {
    let (status, body) = send(&app(&World::new()), "GET", "/api/v1/apps/updates", None).await;
    assert_eq!((status, body), (StatusCode::OK, serde_json::json!([])));
}

#[tokio::test]
async fn streams_job_events() {
    let world = World::new();
    world.install("notes");
    let app = app(&world);
    let res = app
        .clone()
        .oneshot(Request::get("/api/v1/apps/events").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.headers()["content-type"], "text/event-stream");
    let mut body = res.into_body();
    send(&app, "POST", "/api/v1/apps/notes/update", None).await;
    let frame = body.frame().await.unwrap().unwrap().into_data().unwrap();
    let text = String::from_utf8(frame.to_vec()).unwrap();
    assert!(text.starts_with("event: job\n"), "{text}");
    assert!(text.contains("\"kind\":\"update\""), "{text}");
}

#[tokio::test]
async fn elevated_installs_need_the_approved_permissions() {
    let app = app(&World::new());
    let compose = "services:\n  web:\n    image: nginx:1\n    privileged: true\n";
    let request = |approved: serde_json::Value| {
        Some(serde_json::json!({"id": "cam", "name": "Cam", "compose": compose, "approved": approved}))
    };
    let (status, body) = send(
        &app,
        "POST",
        "/api/v1/apps/custom",
        request(serde_json::Value::Null),
    )
    .await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("app_permissions_unapproved"))
    );
    let approved = serde_json::json!({
        "hostNetwork": false, "privileged": true, "hostProcesses": false, "dockerSocket": false,
        "devices": [], "capabilities": [], "sharedFolders": [], "systemPaths": [],
        "securityOptions": [], "elevated": true
    });
    let (status, body) = send(&app, "POST", "/api/v1/apps/custom", request(approved)).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
}

#[tokio::test]
async fn updates_take_an_optional_approval() {
    let world = World::new();
    world.install("notes");
    let app = app(&world);
    let (status, body) = send(
        &app,
        "POST",
        "/api/v1/apps/notes/update",
        Some(serde_json::json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
}

#[tokio::test]
async fn repairs_the_permissions_of_installed_apps() {
    let world = World::new();
    world.install("notes");
    let app = app(&world);
    let (status, body) = send(&app, "POST", "/api/v1/apps/notes/repair-permissions", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, serde_json::json!({"created": 0, "fixed": 0}));
    let (status, _) = send(&app, "POST", "/api/v1/apps/ghost/repair-permissions", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(&app, "POST", "/api/v1/apps/Bad!/repair-permissions", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn library_install_uses_planned_service_and_requires_explicit_write_access() {
    let world = World::new();
    let app = app(&world);
    let (_, body) = send(&app, "GET", "/api/v1/apps/plan?storeId=web", None).await;
    assert_eq!(body["libraryService"], "web");
    for folder in ["", "AppData/other", "../media", "/media"] {
        let request = serde_json::json!({"storeId": "web", "library": {"service": "web", "folder": folder}});
        let (status, _) = send(&app, "POST", "/api/v1/apps/install", Some(request)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    assert!(world.tasks.lock().unwrap().is_empty());
    let request = serde_json::json!({"storeId":"web", "library": {"service":"web","folder":"Media"}});
    let (status, _) = send(&app, "POST", "/api/v1/apps/install", Some(request)).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let folders = world.settings.lock().unwrap().overrides.volumes.clone();
    assert_eq!(folders[0].host_path, "/files/Media");
    assert!(folders[0].read_only);
}
