#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with the other tests
mod support {
    pub mod app_jobs_world;
    pub mod app_world_ports;
    pub mod no_session;
}

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::docker_space::{self, DockerSpaceState};
use lar_application::docker_space::{
    CleanDockerSpace, CleanupLock, DockerSpaceDeps, GetAutoClean, GetDockerSpace, PreviewCleanup,
    SetAutoClean,
};
use lar_domain::DomainError;
use lar_domain::docker_space::{
    AutoClean, AutoCleanStore, ContainerRun, DockerContainer, DockerImage, DockerInventory, DockerSpace,
    DockerVolume,
};
use serde_json::{Value, json};
use support::app_jobs_world::World;
use support::no_session::without_session;
use tower::ServiceExt;

/// Docker in memory: an installed app's image, an old one, a rollback, a
/// stopped container and two volumes.
#[derive(Default)]
struct Docker {
    removed: Mutex<Vec<String>>,
    auto: Mutex<AutoClean>,
}

fn image(id: &str, tag: &str) -> DockerImage {
    DockerImage {
        id: id.into(),
        tags: vec![tag.into()],
        digests: Vec::new(),
        size: 1000,
        shared_size: Some(0),
    }
}

#[async_trait]
impl DockerSpace for Docker {
    async fn inventory(&self) -> Result<DockerInventory, DomainError> {
        Ok(DockerInventory {
            images: vec![
                image("sha256:app", "nginx:1"),
                image("sha256:old", "nginx:0.9"),
                image("sha256:rb", "lar-rollback/web-web:prev"),
            ],
            containers: vec![DockerContainer {
                id: "c1".into(),
                name: "leftover".into(),
                image_id: "sha256:gone".into(),
                run: ContainerRun::Stopped,
                size: 5,
                labels: BTreeMap::new(),
                volumes: vec!["data".into()],
            }],
            volumes: vec![
                DockerVolume {
                    name: "data".into(),
                    labels: BTreeMap::new(),
                    size: Some(50),
                },
                DockerVolume {
                    name: "homeio_db".into(),
                    labels: BTreeMap::new(),
                    size: Some(70),
                },
            ],
            ..DockerInventory::default()
        })
    }
    async fn remove_container(&self, id: &str) -> Result<(), DomainError> {
        self.removed.lock().unwrap().push(id.into());
        Ok(())
    }
    async fn remove_image(&self, image: &DockerImage) -> Result<(), DomainError> {
        self.removed.lock().unwrap().push(image.id.clone());
        Ok(())
    }
    async fn remove_volume(&self, name: &str) -> Result<(), DomainError> {
        self.removed.lock().unwrap().push(name.into());
        Ok(())
    }
    async fn prune_build_cache(&self) -> Result<u64, DomainError> {
        Ok(0)
    }
}

#[async_trait]
impl AutoCleanStore for Docker {
    async fn get(&self) -> Result<AutoClean, DomainError> {
        Ok(*self.auto.lock().unwrap())
    }
    async fn set_enabled(&self, enabled: bool) -> Result<(), DomainError> {
        self.auto.lock().unwrap().enabled = enabled;
        Ok(())
    }
    async fn record_run(&self, at: SystemTime) -> Result<(), DomainError> {
        self.auto.lock().unwrap().last_run = Some(at);
        Ok(())
    }
}

fn app() -> (axum::Router, Arc<Docker>) {
    let docker = Arc::new(Docker::default());
    let world = World::new();
    world.install("web");
    let deps = DockerSpaceDeps {
        space: docker.clone(),
        apps: world.clone(),
        files: world.clone(),
        settings: world,
        running: Arc::new(CleanupLock::default()),
    };
    let state = DockerSpaceState {
        usage: GetDockerSpace::new(deps.clone()),
        preview: PreviewCleanup::new(deps.clone()),
        clean: CleanDockerSpace::new(deps),
        get_auto: GetAutoClean::new(docker.clone()),
        set_auto: SetAutoClean::new(docker.clone()),
    };
    let router = axum::Router::new().nest("/api/v1/docker/space", docker_space::routes(state));
    (router, docker)
}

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

fn all() -> Value {
    json!({ "images": true, "volumes": true, "buildCache": true, "stoppedContainers": true })
}

#[tokio::test]
async fn the_overview_counts_what_the_rules_would_free() {
    let (app, _) = app();
    let (status, json) = send(&app, "GET", "/api/v1/docker/space", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["images"]["count"], 3);
    assert_eq!(json["images"]["reclaimableCount"], 1);
    assert_eq!(json["containers"]["unusedCount"], 1);
    assert_eq!(json["volumes"]["reclaimableBytes"], 50);
    assert_eq!(json["reclaimableBytes"], 1055);
}

#[tokio::test]
async fn the_preview_lists_removals_and_reasons_without_removing() {
    let (app, docker) = app();
    let (status, json) = send(&app, "POST", "/api/v1/docker/space/preview", Some(all())).await;
    assert_eq!(status, StatusCode::OK);
    let ids: Vec<&str> = json["remove"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["c1", "sha256:old", "data"]);
    assert_eq!(json["remove"][0]["kind"], "container");
    let reasons: BTreeMap<&str, &str> = json["kept"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| (k["item"]["id"].as_str().unwrap(), k["reason"].as_str().unwrap()))
        .collect();
    assert_eq!(reasons["sha256:app"], "appImage");
    assert_eq!(reasons["sha256:rb"], "rollback");
    assert_eq!(reasons["homeio_db"], "legacy");
    assert!(docker.removed.lock().unwrap().is_empty());
}

#[tokio::test]
async fn the_cleanup_removes_exactly_the_plan() {
    let (app, docker) = app();
    let scope = json!({ "images": true, "volumes": false, "buildCache": false, "stoppedContainers": false });
    let (status, json) = send(&app, "POST", "/api/v1/docker/space/clean", Some(scope)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["freedBytes"], 1000);
    assert_eq!(json["failed"], json!([]));
    assert_eq!(*docker.removed.lock().unwrap(), ["sha256:old"]);
}

#[tokio::test]
async fn an_empty_or_malformed_scope_is_refused() {
    let (app, _) = app();
    let none = json!({ "images": false, "volumes": false, "buildCache": false, "stoppedContainers": false });
    let (status, json) = send(&app, "POST", "/api/v1/docker/space/clean", Some(none)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["code"], "docker_cleanup_empty");
    let (status, json) = send(
        &app,
        "POST",
        "/api/v1/docker/space/preview",
        Some(json!({ "images": true })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["code"], "invalid");
}

#[tokio::test]
async fn switches_the_weekly_cleanup() {
    let (app, _) = app();
    let (_, json) = send(&app, "GET", "/api/v1/docker/space/auto", None).await;
    assert_eq!(json, json!({ "enabled": false, "lastRunAt": null }));
    let (status, json) = send(
        &app,
        "PUT",
        "/api/v1/docker/space/auto",
        Some(json!({ "enabled": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["enabled"], true);
    let (status, _) = send(
        &app,
        "PUT",
        "/api/v1/docker/space/auto",
        Some(json!({ "on": true })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn needs_a_session() {
    let (app, docker) = app();
    let app = without_session(app);
    for (method, uri) in [
        ("GET", "/api/v1/docker/space"),
        ("POST", "/api/v1/docker/space/clean"),
    ] {
        let (status, _) = send(&app, method, uri, Some(all())).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri}");
    }
    assert!(docker.removed.lock().unwrap().is_empty());
}
