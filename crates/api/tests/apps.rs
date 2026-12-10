#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::apps::{self, AppsState};
use lar_application::apps::{
    ControlApp, ControlContainer, FollowContainerLogs, GetContainerLogs, GetInstallStatus, InstallApp,
    InstallPorts, ListContainers, ListInstalledApps, UninstallApp, UpdateApp,
};
use lar_domain::DomainError;
use lar_domain::apps::{
    AppFiles, AppId, AppRecord, AppRepository, ComposeRunner, Container, ContainerAction, ContainerEngine,
    ContainerId, ContainerState, ContainerStats, InstallDefaults, InstallStatus, LogStream, PortBinding,
    RenderSettings, Task, TaskRunner,
};
use lar_domain::store::{Catalog, CatalogStore, PortProtocol, ServicePort, StoreApp};
use tower::ServiceExt;

// ---- fake ports -------------------------------------------------------------

/// Docker with containers that follow `act` calls; `missing` makes it absent.
#[derive(Default)]
struct Engine {
    containers: Mutex<Vec<Container>>,
    missing: bool,
}

fn container(id: &str, project: Option<&str>, host_port: Option<u16>) -> Container {
    Container {
        id: ContainerId::parse(id).unwrap(),
        name: id.into(),
        image: "nginx:1".into(),
        state: ContainerState::Running,
        status: "Up 1 minute".into(),
        project: project.map(Into::into),
        service: None,
        ports: host_port
            .map(|p| PortBinding {
                host_port: p,
                container_port: 80,
                protocol: PortProtocol::Tcp,
            })
            .into_iter()
            .collect(),
        created: 1_700_000_000,
    }
}

impl Engine {
    fn check(&self) -> Result<(), DomainError> {
        if self.missing {
            Err(DomainError::Unavailable("Docker"))
        } else {
            Ok(())
        }
    }
}

#[async_trait]
impl ContainerEngine for Engine {
    async fn list(&self) -> Result<Vec<Container>, DomainError> {
        self.check()?;
        Ok(self.containers.lock().unwrap().clone())
    }

    async fn stats(&self, ids: &[ContainerId]) -> Result<HashMap<ContainerId, ContainerStats>, DomainError> {
        let stats = ContainerStats {
            cpu_percent: 2.5,
            memory_bytes: 1024,
        };
        Ok(ids.iter().map(|id| (id.clone(), stats)).collect())
    }

    async fn act(&self, id: &ContainerId, action: ContainerAction) -> Result<(), DomainError> {
        self.check()?;
        let mut list = self.containers.lock().unwrap();
        let c = list
            .iter_mut()
            .find(|c| &c.id == id)
            .ok_or_else(|| DomainError::NotFound("container".into()))?;
        c.state = match action {
            ContainerAction::Stop => ContainerState::Exited,
            _ => ContainerState::Running,
        };
        Ok(())
    }

    async fn logs(&self, id: &ContainerId, tail: usize) -> Result<Vec<String>, DomainError> {
        self.check()?;
        if !self.containers.lock().unwrap().iter().any(|c| &c.id == id) {
            return Err(DomainError::NotFound("container".into()));
        }
        Ok((1..=tail.min(3)).map(|i| format!("line {i}")).collect())
    }

    async fn follow_logs(&self, id: &ContainerId, tail: usize) -> Result<LogStream, DomainError> {
        let lines = self.logs(id, tail).await?;
        Ok(Box::pin(futures_util::stream::iter(lines.into_iter().map(Ok))))
    }
}

/// Compose that "starts" the app by adding a container to the engine.
struct Compose(Arc<Engine>);

#[async_trait]
impl ComposeRunner for Compose {
    async fn pull(&self, _: &AppId, _: &[PathBuf]) -> Result<(), DomainError> {
        Ok(())
    }

    async fn up(&self, app: &AppId, _: &[PathBuf]) -> Result<(), DomainError> {
        let c = container(&format!("{app}-web"), Some(&app.project()), Some(3004));
        self.0.containers.lock().unwrap().push(c);
        Ok(())
    }

    async fn down(&self, app: &AppId, _: &[PathBuf], _: bool) -> Result<(), DomainError> {
        let project = app.project();
        self.0
            .containers
            .lock()
            .unwrap()
            .retain(|c| c.project.as_deref() != Some(project.as_str()));
        Ok(())
    }
}

#[derive(Default)]
struct Files(Mutex<Vec<AppId>>);

#[async_trait]
impl AppFiles for Files {
    async fn write(&self, app: &AppId, _: &str, _: &RenderSettings) -> Result<Vec<PathBuf>, DomainError> {
        self.0.lock().unwrap().push(app.clone());
        self.files(app).await
    }

    async fn files(&self, app: &AppId) -> Result<Vec<PathBuf>, DomainError> {
        let known = self.0.lock().unwrap().contains(app);
        Ok(known.then(|| PathBuf::from("/apps/x.yml")).into_iter().collect())
    }

    async fn remove(&self, app: &AppId) -> Result<(), DomainError> {
        self.0.lock().unwrap().retain(|a| a != app);
        Ok(())
    }

    async fn remove_data(&self, _: &AppId) -> Result<(), DomainError> {
        Ok(())
    }
}

#[derive(Default)]
struct Repo(Mutex<BTreeMap<AppId, AppRecord>>);

#[async_trait]
impl AppRepository for Repo {
    async fn list(&self) -> Result<Vec<AppRecord>, DomainError> {
        Ok(self.0.lock().unwrap().values().cloned().collect())
    }

    async fn get(&self, id: &AppId) -> Result<Option<AppRecord>, DomainError> {
        Ok(self.0.lock().unwrap().get(id).cloned())
    }

    async fn claim(&self, r: &AppRecord) -> Result<(), DomainError> {
        let mut map = self.0.lock().unwrap();
        if map
            .get(&r.id)
            .is_some_and(|old| !matches!(old.status, InstallStatus::Failed(_)))
        {
            return Err(DomainError::Conflict("already installed".into()));
        }
        map.insert(r.id.clone(), r.clone());
        Ok(())
    }

    async fn set_status(&self, id: &AppId, status: &InstallStatus) -> Result<(), DomainError> {
        if let Some(r) = self.0.lock().unwrap().get_mut(id) {
            r.status = status.clone();
        }
        Ok(())
    }

    async fn delete(&self, id: &AppId) -> Result<(), DomainError> {
        self.0.lock().unwrap().remove(id);
        Ok(())
    }

    async fn fail_unfinished(&self) -> Result<(), DomainError> {
        Ok(())
    }
}

struct Spawn;

impl TaskRunner for Spawn {
    fn spawn(&self, task: Task) {
        tokio::spawn(task);
    }
}

struct OneApp(Arc<Catalog>);

#[async_trait]
impl CatalogStore for OneApp {
    fn current(&self) -> Arc<Catalog> {
        self.0.clone()
    }

    async fn replace(&self, _: Catalog) -> Result<(), DomainError> {
        Ok(())
    }
}

fn speedtest() -> StoreApp {
    StoreApp {
        id: AppId::parse("speedtest").unwrap(),
        name: "SpeedTest".into(),
        tagline: String::new(),
        description: String::new(),
        category: "Networking".into(),
        developer: String::new(),
        icon: "https://example.com/icon.svg".into(),
        screenshots: vec![],
        architectures: vec!["amd64".into(), "arm64".into()],
        main_service: "web".into(),
        web_port: Some(3004),
        web_path: "/".into(),
        version: "2.0".into(),
        ports: vec![ServicePort {
            service: "web".into(),
            published: 3004,
            target: 3000,
            protocol: PortProtocol::Tcp,
        }],
        compose: Arc::from("services: {}"),
    }
}

fn app_with(engine: Engine) -> axum::Router {
    let engine = Arc::new(engine);
    let compose = Arc::new(Compose(engine.clone()));
    let files = Arc::new(Files::default());
    let repo = Arc::new(Repo::default());
    let tasks = Arc::new(Spawn);
    let catalog = Arc::new(OneApp(Arc::new(Catalog {
        apps: vec![speedtest()],
        ..Catalog::default()
    })));
    let install = InstallApp::new(
        InstallPorts {
            catalog,
            engine: engine.clone(),
            compose: compose.clone(),
            files: files.clone(),
            repo: repo.clone(),
            tasks: tasks.clone(),
        },
        InstallDefaults {
            arch: "arm64".into(),
            puid: 1000,
            pgid: 1000,
            tz: "UTC".into(),
            reserved_ports: vec![3000],
        },
    );
    let state = AppsState {
        list: ListInstalledApps::new(engine.clone(), repo.clone()),
        list_containers: ListContainers::new(engine.clone()),
        control_app: ControlApp::new(engine.clone()),
        control_container: ControlContainer::new(engine.clone()),
        logs: GetContainerLogs::new(engine.clone()),
        follow_logs: FollowContainerLogs::new(engine.clone()),
        install,
        status: GetInstallStatus::new(repo.clone()),
        update: UpdateApp::new(compose.clone(), files.clone(), repo.clone(), tasks),
        uninstall: UninstallApp::new(engine, compose, files, repo),
    };
    axum::Router::new().nest("/api/v1/apps", apps::routes(state))
}

fn app() -> axum::Router {
    app_with(Engine {
        containers: Mutex::new(vec![container("nginx", None, Some(80))]),
        missing: false,
    })
}

// ---- request helpers --------------------------------------------------------

struct Reply {
    status: StatusCode,
    content_type: String,
    text: String,
}

impl Reply {
    fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.text).unwrap_or(serde_json::Value::Null)
    }
}

async fn send(app: &axum::Router, method: &str, uri: &str, body: Option<serde_json::Value>) -> Reply {
    let mut req = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(json) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let content_type = res
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|v| v.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Reply {
        status,
        content_type,
        text: String::from_utf8_lossy(&bytes).into_owned(),
    }
}

async fn wait_until_ready(app: &axum::Router, id: &str) -> serde_json::Value {
    for _ in 0..100 {
        let status = send(app, "GET", &format!("/api/v1/apps/{id}/status"), None)
            .await
            .json();
        if status["status"] != "pulling" && status["status"] != "starting" {
            return status;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("install never finished");
}

// ---- tests ------------------------------------------------------------------

#[tokio::test]
async fn install_runs_in_the_background_then_lists_the_app() {
    let app = app();
    let started = send(
        &app,
        "POST",
        "/api/v1/apps/install",
        Some(serde_json::json!({ "appId": "speedtest" })),
    )
    .await;
    assert_eq!(started.status, StatusCode::ACCEPTED);
    let json = started.json();
    assert_eq!(json["id"], "speedtest");
    assert_eq!(json["status"], "pulling");
    assert_eq!(json["webPort"], 3004);
    assert_eq!(json["message"], serde_json::Value::Null);

    assert_eq!(wait_until_ready(&app, "speedtest").await["status"], "ready");

    let list = send(&app, "GET", "/api/v1/apps", None).await;
    assert_eq!(list.status, StatusCode::OK);
    let apps = list.json();
    assert_eq!(apps.as_array().unwrap().len(), 1);
    let installed = &apps[0];
    assert_eq!(installed["name"], "SpeedTest");
    assert_eq!(installed["state"], "running");
    assert_eq!(installed["webPath"], "/");
    assert_eq!(installed["memoryBytes"], 1024);
    assert_eq!(installed["containers"][0]["ports"][0]["hostPort"], 3004);
    assert_eq!(installed["containers"][0]["created"], "2023-11-14T22:13:20Z");

    let again = send(
        &app,
        "POST",
        "/api/v1/apps/install",
        Some(serde_json::json!({ "appId": "speedtest" })),
    )
    .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn status_stream_sends_progress_and_ends_when_ready() {
    let app = app();
    send(
        &app,
        "POST",
        "/api/v1/apps/install",
        Some(serde_json::json!({ "appId": "speedtest" })),
    )
    .await;
    let stream = send(&app, "GET", "/api/v1/apps/speedtest/status/stream", None).await;
    assert_eq!(stream.status, StatusCode::OK);
    assert!(stream.content_type.starts_with("text/event-stream"));
    assert!(stream.text.contains("event: status"));
    assert!(
        stream.text.trim_end().ends_with(r#""webPath":"/"}"#),
        "{}",
        stream.text
    );
    assert!(stream.text.contains(r#""status":"ready""#));

    let unknown = send(&app, "GET", "/api/v1/apps/nope/status/stream", None).await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn busy_port_is_409_with_a_suggestion_and_moving_it_works() {
    let app = app_with(Engine {
        containers: Mutex::new(vec![container("other", None, Some(3004))]),
        missing: false,
    });
    let clash = send(
        &app,
        "POST",
        "/api/v1/apps/install",
        Some(serde_json::json!({ "appId": "speedtest" })),
    )
    .await;
    assert_eq!(clash.status, StatusCode::CONFLICT);
    assert_eq!(clash.json()["error"], "port 3004 is already in use, try 3005");

    let body = serde_json::json!({ "appId": "speedtest", "ports": { "3004": 3005 } });
    let moved = send(&app, "POST", "/api/v1/apps/install", Some(body)).await;
    assert_eq!(moved.status, StatusCode::ACCEPTED);
    assert_eq!(moved.json()["webPort"], 3005);
}

#[tokio::test]
async fn install_validation_errors() {
    let app = app();
    let unknown = send(
        &app,
        "POST",
        "/api/v1/apps/install",
        Some(serde_json::json!({ "appId": "nope" })),
    )
    .await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    let bad_id = send(
        &app,
        "POST",
        "/api/v1/apps/install",
        Some(serde_json::json!({ "appId": "../x" })),
    )
    .await;
    assert_eq!(bad_id.status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_id.json()["code"], "invalid");
}

#[tokio::test]
async fn app_actions_update_and_uninstall() {
    let app = app();
    send(
        &app,
        "POST",
        "/api/v1/apps/install",
        Some(serde_json::json!({ "appId": "speedtest" })),
    )
    .await;
    wait_until_ready(&app, "speedtest").await;

    let stop = send(&app, "POST", "/api/v1/apps/speedtest/stop", None).await;
    assert_eq!(stop.status, StatusCode::NO_CONTENT);
    assert_eq!(
        send(&app, "GET", "/api/v1/apps", None).await.json()[0]["state"],
        "stopped"
    );
    let bad = send(&app, "POST", "/api/v1/apps/speedtest/explode", None).await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);

    let update = send(&app, "POST", "/api/v1/apps/speedtest/update", None).await;
    assert_eq!(update.status, StatusCode::ACCEPTED);
    assert_eq!(update.json()["status"], "pulling");
    wait_until_ready(&app, "speedtest").await;

    let removed = send(&app, "DELETE", "/api/v1/apps/speedtest?deleteData=1", None).await;
    assert_eq!(removed.status, StatusCode::NO_CONTENT);
    let gone = send(&app, "GET", "/api/v1/apps/speedtest/status", None).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    assert_eq!(
        send(&app, "DELETE", "/api/v1/apps/speedtest", None).await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn loose_containers_actions_and_logs() {
    let app = app();
    let list = send(&app, "GET", "/api/v1/apps/containers", None).await;
    assert_eq!(list.status, StatusCode::OK);
    let json = list.json();
    assert_eq!(json[0]["name"], "nginx");
    assert_eq!(json[0]["state"], "running");
    assert_eq!(json[0]["cpuPercent"], 2.5);

    let stop = send(&app, "POST", "/api/v1/apps/containers/nginx/stop", None).await;
    assert_eq!(stop.status, StatusCode::NO_CONTENT);
    let missing = send(&app, "POST", "/api/v1/apps/containers/ghost/start", None).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);

    let logs = send(&app, "GET", "/api/v1/apps/containers/nginx/logs?tail=2", None).await;
    assert_eq!(logs.json()["lines"], serde_json::json!(["line 1", "line 2"]));
    let bad_tail = send(&app, "GET", "/api/v1/apps/containers/nginx/logs?tail=lots", None).await;
    assert_eq!(bad_tail.status, StatusCode::BAD_REQUEST);
    let too_many = send(&app, "GET", "/api/v1/apps/containers/nginx/logs?tail=99999", None).await;
    assert_eq!(too_many.status, StatusCode::BAD_REQUEST);

    let stream = send(&app, "GET", "/api/v1/apps/containers/nginx/logs/stream", None).await;
    assert_eq!(stream.status, StatusCode::OK);
    assert!(stream.content_type.starts_with("text/event-stream"));
    assert!(
        stream.text.contains("event: line\ndata: line 3"),
        "{}",
        stream.text
    );
    let ghost = send(&app, "GET", "/api/v1/apps/containers/ghost/logs/stream", None).await;
    assert_eq!(ghost.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn docker_missing_is_503_with_a_clear_message() {
    let app = app_with(Engine {
        missing: true,
        ..Engine::default()
    });
    for (method, uri) in [
        ("GET", "/api/v1/apps"),
        ("GET", "/api/v1/apps/containers"),
        ("POST", "/api/v1/apps/containers/nginx/start"),
    ] {
        let reply = send(&app, method, uri, None).await;
        assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE, "{uri}");
        assert_eq!(reply.json()["code"], "unavailable");
        assert_eq!(reply.json()["error"], "Docker is not available on this machine");
    }
}
