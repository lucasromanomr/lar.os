#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::ups::{self, UpsState};
use lar_application::ups::{GetUps, SetUpUps, UpdateUpsSettings, UpsDeps};
use lar_domain::DomainError;
use lar_domain::notifications::{NewNotification, Notifier};
use lar_domain::ups::{UpsDevice, UpsMonitor, UpsReading, UpsSettings, UpsSettingsStore, UpsSetup};
use serde_json::{Value, json};
use tower::ServiceExt;

#[derive(Default)]
struct Fake {
    installed: Mutex<bool>,
    settings: Mutex<Option<UpsSettings>>,
}

#[async_trait]
impl UpsMonitor for Fake {
    async fn read(&self) -> Result<Option<UpsDevice>, DomainError> {
        if !*self.installed.lock().unwrap() {
            return Err(DomainError::unavailable_rule("ups_nut_missing", "no NUT"));
        }
        let reading = UpsReading {
            on_battery: true,
            charge: Some(64),
            runtime_seconds: Some(900),
            ..UpsReading::default()
        };
        Ok(Some(UpsDevice {
            name: "lar".into(),
            model: Some("Back-UPS".into()),
            reading,
        }))
    }
}

#[async_trait]
impl UpsSetup for Fake {
    async fn configure(&self) -> Result<String, DomainError> {
        *self.installed.lock().unwrap() = true;
        Ok("lar".into())
    }
}

#[async_trait]
impl UpsSettingsStore for Fake {
    async fn get(&self) -> Result<UpsSettings, DomainError> {
        Ok(self.settings.lock().unwrap().unwrap_or_default())
    }
    async fn save(&self, s: UpsSettings) -> Result<(), DomainError> {
        *self.settings.lock().unwrap() = Some(s);
        Ok(())
    }
}

#[async_trait]
impl Notifier for Fake {
    async fn notify(&self, _: NewNotification) {}
}

fn app() -> Router {
    let fake = Arc::new(Fake::default());
    let deps = UpsDeps {
        monitor: fake.clone(),
        setup: fake.clone(),
        settings: fake.clone(),
        notifier: fake,
    };
    let state = UpsState {
        get: GetUps::new(deps.clone()),
        update: UpdateUpsSettings::new(deps.clone()),
        set_up: SetUpUps::new(deps),
    };
    Router::new().nest("/api/v1/ups", ups::routes(state))
}

async fn call(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");
    let res = app
        .clone()
        .oneshot(
            req.body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    (
        status,
        serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn setup_then_read_and_save_settings() {
    let app = app();
    let (_, got) = call(&app, "GET", "/api/v1/ups", None).await;
    assert_eq!(
        (got["nut"].as_str(), got["settings"]["shutdownAt"].as_u64()),
        (Some("missing"), Some(30))
    );
    let (status, got) = call(&app, "POST", "/api/v1/ups/setup", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (got["nut"].as_str(), got["ups"]["charge"].as_u64()),
        (Some("ready"), Some(64))
    );
    let (status, got) = call(
        &app,
        "PUT",
        "/api/v1/ups/settings",
        Some(json!({ "shutdown": true, "shutdownAt": 95 })),
    )
    .await;
    assert_eq!(
        (status, got["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("ups_threshold_invalid"))
    );
    let (status, _) = call(
        &app,
        "PUT",
        "/api/v1/ups/settings",
        Some(json!({ "shutdown": false, "shutdownAt": 50 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}
