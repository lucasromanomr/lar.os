#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with the other app job tests
mod support {
    pub mod app_jobs_router;
    pub mod app_jobs_world;
    pub mod app_world_ports;
}

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use support::app_jobs_router::app;
use support::app_jobs_world::World;
use tower::ServiceExt;

async fn send(app: &axum::Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    let req = req
        .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn shows_the_install_notes_kept_with_the_app() {
    let world = World::new();
    world.install("web");
    world.apps.lock().unwrap()[0].notes = lar_domain::store::LocalizedText::new("User `admin`", None);
    let (status, body) = send(&app(&world), "GET", "/api/v1/apps/web/settings", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["notes"], json!({"en": "User `admin`", "ptBr": null}));
}

#[tokio::test]
async fn reads_default_settings() {
    let world = World::new();
    world.install("web");
    let (status, body) = send(&app(&world), "GET", "/api/v1/apps/web/settings", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({"autoUpdate": false, "restart": "file", "memoryMib": null, "readOnly": [], "network": "default", "gpu": "none", "imagePolicy": "follow", "imageTags": [], "binds": [],
            "displayName": null, "iconUrl": null, "openInWindow": false, "ports": [], "env": [], "volumes": [], "labels": [],
            "fileServices": [{"service": "web", "imageTag": "1", "restart": null, "memory": null, "network": "default", "env": ["TOKEN", "MODE"], "labels": [], "binds": []}],
            "services": ["web"], "filePorts": [{"service": "web", "containerPort": 80, "protocol": "tcp", "hostPort": 8080}], "notes": null})
    );
    let (status, _) = send(&app(&world), "GET", "/api/v1/apps/ghost/settings", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn settings_report_only_safe_fields_from_the_base_file() {
    let world = World::new();
    world.install("web");
    *world.base.lock().unwrap() = Some(
        "services:
  web:
    restart: always
    mem_limit: 128m
    network_mode: host
    environment: ['TOKEN=private-value']
    labels: {route: private-label}
    secrets: [private-secret]
    image: private-image
    volumes: ['/private-source:/config:ro']
"
        .into(),
    );
    let app = app(&world);
    let change = json!({"restart": "no", "memoryMib": 512});
    let (status, body) = send(&app, "PATCH", "/api/v1/apps/web/settings", Some(change)).await;
    assert_eq!(status, StatusCode::OK);
    let settings = &body["settings"];
    assert_eq!(settings["restart"], "no");
    let summary = &settings["fileServices"];
    assert!(!summary.to_string().contains("private-"));
    assert_eq!(
        summary,
        &json!([{
            "service": "web", "imageTag": "latest", "restart": "always", "memory": "128m", "network": "host",
            "env": ["TOKEN"], "labels": ["route"], "binds": [{"index": 0, "readOnly": true}]
        }])
    );
}

#[tokio::test]
async fn patches_settings_and_starts_a_job_when_containers_change() {
    let world = World::new();
    world.install("web");
    let app = app(&world);
    let (status, body) = send(
        &app,
        "PATCH",
        "/api/v1/apps/web/settings",
        Some(json!({"autoUpdate": true})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (body["settings"]["autoUpdate"].as_bool(), &body["job"]),
        (Some(true), &Value::Null)
    );
    let change = json!({"restart": "unless-stopped", "memoryMib": 512, "network": "shared", "gpu": "auto"});
    let (status, body) = send(&app, "PATCH", "/api/v1/apps/web/settings", Some(change)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["job"]["appId"], "web");
    assert_eq!(body["settings"]["restart"], "unless-stopped");
    assert_eq!(body["settings"]["gpu"], "auto");
    assert_eq!(body["settings"]["autoUpdate"], true, "fields left out are kept");
    let (_, jobs) = send(&app, "GET", "/api/v1/apps/jobs", None).await;
    assert_eq!(jobs[0]["kind"], "reconfigure");
}

#[tokio::test]
async fn changes_one_tag_and_keeps_it_on_unrelated_patches() {
    let world = World::new();
    world.install("web");
    let app = app(&world);
    let uri = "/api/v1/apps/web/settings";
    let tags = json!([{"service": "web", "tag": "1.5"}]);
    let (status, saved) = send(&app, "PATCH", uri, Some(json!({"imageTags": tags}))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(saved["job"]["appId"], "web");
    assert_eq!(saved["settings"]["imageTags"], tags);
    assert_eq!(saved["settings"]["fileServices"][0]["imageTag"], "1");
    let task = world.tasks.lock().unwrap().pop().unwrap();
    task.await;
    let (_, body) = send(&app, "GET", "/api/v1/apps/web/versions", None).await;
    assert_eq!(body["services"][0]["tag"], "1.5");
    let (_, saved) = send(&app, "PATCH", uri, Some(json!({"autoUpdate": true}))).await;
    assert_eq!(saved["settings"]["imageTags"], tags);
    assert!(saved["job"].is_null());
    let (status, reset) = send(&app, "PATCH", uri, Some(json!({"imageTags": []}))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(reset["settings"]["imageTags"], json!([]));
    assert_eq!(reset["settings"]["fileServices"][0]["imageTag"], "1");
    assert_eq!(reset["job"]["appId"], "web");
}

#[tokio::test]
async fn rejects_bad_settings() {
    let world = World::new();
    world.install("web");
    let app = app(&world);
    for (bad, code) in [
        (
            json!({"imageTags": [{"service": "web", "tag": "repo:tag"}]}),
            "app_image_tag_invalid",
        ),
        (json!({"memoryMib": 4}), "app_memory_limit_range"),
        (json!({"readOnly": ["/etc"]}), "app_folder_not_mounted"),
        (json!({"displayName": "   "}), "app_name_length"),
        (json!({"iconUrl": "javascript:x"}), "app_icon_invalid"),
        (
            json!({"env": [{"service": "web", "name": "1X", "value": ""}]}),
            "app_env_name_invalid",
        ),
        (
            json!({"volumes": [{"service": "web", "hostPath": "/etc", "containerPath": "/x", "readOnly": false}]}),
            "app_volume_outside_roots",
        ),
        (
            json!({"labels": [{"service": "web", "key": "lar.component", "value": "x"}]}),
            "app_label_reserved",
        ),
        (
            json!({"ports": [{"service": "ghost", "containerPort": 80, "protocol": "tcp", "hostPort": 81}]}),
            "app_service_unknown",
        ),
    ] {
        let (status, body) = send(&app, "PATCH", "/api/v1/apps/web/settings", Some(bad)).await;
        assert_eq!((status, &body["code"]), (StatusCode::BAD_REQUEST, &json!(code)));
    }
    let (status, _) = send(
        &app,
        "PATCH",
        "/api/v1/apps/web/settings",
        Some(json!({"network": "mesh"})),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn lists_the_gpu_hardware() {
    let (status, body) = send(&app(&World::new()), "GET", "/api/v1/apps/gpu", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["renderNodes"], json!(["/dev/dri/renderD128"]));
    assert_eq!(body["videoDevices"], json!(["/dev/video10", "/dev/media0"]));
    assert_eq!(
        (body["groups"].clone(), body["available"].clone()),
        (json!([44, 993]), json!(true))
    );
}

#[tokio::test]
async fn shows_running_versions_and_pins_the_build() {
    let world = World::new();
    world.install("web");
    let app = app(&world);
    let (status, body) = send(&app, "GET", "/api/v1/apps/web/versions", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({"pinned": false, "services": [{
            "service": "web", "image": "nginx", "tag": "1", "moving": false, "pinned": false,
            "currentVersion": "1", "currentDigest": "sha256:1", "builtAt": null,
            "kind": null, "availableVersion": null, "availableDigest": null
        }]})
    );
    let pin = json!({"imagePolicy": "pinned"});
    let (status, body) = send(&app, "PATCH", "/api/v1/apps/web/settings", Some(pin)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["settings"]["imagePolicy"], "pinned");
    assert_eq!(body["job"]["appId"], "web", "pinning recreates the containers");
    let (_, body) = send(&app, "GET", "/api/v1/apps/web/versions", None).await;
    assert_eq!(
        (&body["pinned"], &body["services"][0]["pinned"]),
        (&json!(true), &json!(true))
    );
    let (status, _) = send(&app, "GET", "/api/v1/apps/ghost/versions", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn names_apps_without_a_job_and_adds_ports_and_variables_with_one() {
    let world = World::new();
    world.install("web");
    let app = app(&world);
    let name = json!({"displayName": "  Blog  ", "iconUrl": "/icons/blog.png", "openInWindow": true});
    let (status, body) = send(&app, "PATCH", "/api/v1/apps/web/settings", Some(name)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (
            &body["settings"]["displayName"],
            &body["settings"]["openInWindow"],
            &body["job"]
        ),
        (&json!("Blog"), &json!(true), &Value::Null)
    );
    let extra = json!({
        "ports": [{"service": "web", "containerPort": 80, "protocol": "tcp", "hostPort": 8081}],
        "env": [{"service": "web", "name": "TOKEN", "value": "s3cret"}],
        "volumes": [{"service": "web", "hostPath": "/files/Media", "containerPath": "/media", "readOnly": true}],
        "labels": [{"service": "web", "key": "traefik.enable", "value": "true"}]
    });
    let (status, body) = send(&app, "PATCH", "/api/v1/apps/web/settings", Some(extra)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["job"]["appId"], "web");
    assert_eq!(body["settings"]["ports"][0]["hostPort"], 8081);
    assert_eq!(
        body["settings"]["displayName"], "Blog",
        "fields left out are kept"
    );
    let clear = json!({"displayName": null});
    let (_, body) = send(&app, "PATCH", "/api/v1/apps/web/settings", Some(clear)).await;
    assert_eq!(body["settings"]["displayName"], Value::Null);
}

#[tokio::test]
async fn refuses_a_host_port_in_use() {
    let world = World::new();
    world.install("web");
    world.taken.lock().unwrap().insert(9000);
    let taken =
        json!({"ports": [{"service": "web", "containerPort": 80, "protocol": "tcp", "hostPort": 9000}]});
    let (status, body) = send(&app(&world), "PATCH", "/api/v1/apps/web/settings", Some(taken)).await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::CONFLICT, &json!("app_port_in_use"))
    );
}
