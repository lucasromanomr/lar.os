#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::automations::{self, AutomationsState};
use lar_application::automations::{
    AddAutomation, ListAutomations, RemoveAutomation, RunAutomation, Runner, UpdateAutomation,
};
use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppStatus, ContainerAction};
use lar_domain::auth::Clock;
use lar_domain::automations::{
    AppControl, Automation, AutomationPatch, AutomationStore, NewAutomation, Outcome,
};
use lar_domain::notifications::{NewNotification, Notifier};
use serde_json::{Value, json};
use tower::ServiceExt;

#[derive(Default)]
struct Store(Mutex<Vec<Automation>>);

fn missing(id: i64) -> DomainError {
    DomainError::NotFound(format!("automation {id}"))
}

#[async_trait]
impl AutomationStore for Store {
    async fn list(&self) -> Result<Vec<Automation>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn get(&self, id: i64) -> Result<Automation, DomainError> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .find(|a| a.id == id)
            .cloned()
            .ok_or_else(|| missing(id))
    }
    async fn add(&self, new: &NewAutomation) -> Result<Automation, DomainError> {
        let mut all = self.0.lock().unwrap();
        let a = Automation {
            id: all.len() as i64 + 1,
            name: new.name.clone(),
            trigger: new.trigger.clone(),
            action: new.action.clone(),
            enabled: true,
            last: None,
        };
        all.push(a.clone());
        Ok(a)
    }
    async fn update(&self, id: i64, patch: &AutomationPatch) -> Result<Automation, DomainError> {
        let mut all = self.0.lock().unwrap();
        let a = all.iter_mut().find(|a| a.id == id).ok_or_else(|| missing(id))?;
        if let Some(e) = patch.enabled {
            a.enabled = e;
        }
        Ok(a.clone())
    }
    async fn remove(&self, id: i64) -> Result<(), DomainError> {
        self.0.lock().unwrap().retain(|a| a.id != id);
        Ok(())
    }
    async fn record(&self, id: i64, outcome: &Outcome) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        all.iter_mut()
            .find(|a| a.id == id)
            .ok_or_else(|| missing(id))?
            .last = Some(outcome.clone());
        Ok(())
    }
}

struct Apps;

#[async_trait]
impl AppControl for Apps {
    async fn statuses(&self) -> Result<Vec<(AppId, AppStatus)>, DomainError> {
        Ok(vec![(AppId::parse("immich").unwrap(), AppStatus::Running)])
    }
    async fn control(&self, _: &AppId, _: ContainerAction) -> Result<(), DomainError> {
        Err(DomainError::Unavailable("docker"))
    }
}

struct Quiet;

#[async_trait]
impl Notifier for Quiet {
    async fn notify(&self, _: NewNotification) {}
}

struct Epoch;

impl Clock for Epoch {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
    }
}

fn app() -> axum::Router {
    let store = Arc::new(Store::default());
    let apps = Arc::new(Apps);
    let runner = Runner::new(store.clone(), apps.clone(), Arc::new(Quiet), Arc::new(Epoch));
    let state = AutomationsState {
        list: ListAutomations::new(store.clone()),
        add: AddAutomation::new(store.clone(), apps),
        update: UpdateAutomation::new(store.clone()),
        remove: RemoveAutomation::new(store.clone()),
        run: RunAutomation::new(store, runner),
    };
    axum::Router::new().nest("/api/v1/automations", automations::routes(state))
}

async fn call(app: &axum::Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");
    let body = body.map_or_else(Body::empty, |b| Body::from(b.to_string()));
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn creates_lists_switches_and_runs() {
    let app = app();
    let body = json!({
        "name": "Night restart",
        "trigger": { "kind": "daily", "minute": 240, "days": 127 },
        "action": { "kind": "restart", "app": "immich" }
    });
    let (status, made) = call(&app, "POST", "/api/v1/automations", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(made["trigger"]["minute"], 240);
    assert_eq!(made["action"]["kind"], "restart");
    let (_, off) = call(
        &app,
        "PATCH",
        "/api/v1/automations/1",
        Some(json!({ "enabled": false })),
    )
    .await;
    assert_eq!(off["enabled"], false);
    let (status, run) = call(&app, "POST", "/api/v1/automations/1/run", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(run["error"].as_str().unwrap().contains("docker"));
    let (_, list) = call(&app, "GET", "/api/v1/automations", None).await;
    assert_eq!(list[0]["last"]["at"], "2027-01-15T08:00:00Z");
    let (status, _) = call(&app, "DELETE", "/api/v1/automations/1", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn broken_rules_come_back_with_their_codes() {
    let app = app();
    for (trigger, action, code) in [
        (
            json!({ "kind": "every", "hours": 0 }),
            json!({ "kind": "notify" }),
            "automation_period_invalid",
        ),
        (
            json!({ "kind": "above", "metric": "cpu", "limit": 150, "minutes": 5 }),
            json!({ "kind": "notify" }),
            "automation_limit_invalid",
        ),
        (
            json!({ "kind": "appDown", "app": "jellyfin" }),
            json!({ "kind": "notify" }),
            "automation_app_unknown",
        ),
    ] {
        let body = json!({ "name": "x", "trigger": trigger, "action": action });
        let (status, err) = call(&app, "POST", "/api/v1/automations", Some(body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{code}");
        assert_eq!(err["code"], code);
    }
}
