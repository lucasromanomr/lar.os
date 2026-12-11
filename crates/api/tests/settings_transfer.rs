#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use http_body_util::BodyExt;
use lar_api::settings_transfer::{self, SettingsTransferState};
use lar_application::settings_transfer::{ExportSettings, ImportSettings};
use lar_domain::DomainError;
use lar_domain::factory_reset::ServerRestart;
use lar_domain::settings_transfer::{ImportReport, SettingsSealer, SettingsSnapshot, TransferPassword};
use serde_json::{Value, json};
use tower::ServiceExt;

#[derive(Default)]
struct Fake {
    settings: Mutex<Vec<u8>>,
    restarts: AtomicUsize,
}

#[async_trait]
impl SettingsSealer for Fake {
    async fn seal(&self, plain: Vec<u8>, p: &TransferPassword) -> Result<Vec<u8>, DomainError> {
        Ok([p.expose().as_bytes(), b"|", &plain].concat())
    }
    async fn open(&self, sealed: Vec<u8>, p: &str) -> Result<Vec<u8>, DomainError> {
        let prefix = format!("{p}|");
        sealed
            .strip_prefix(prefix.as_bytes())
            .map(<[u8]>::to_vec)
            .ok_or(DomainError::invalid("settings_transfer_wrong_password", "wrong"))
    }
}

#[async_trait]
impl SettingsSnapshot for Fake {
    async fn export(&self) -> Result<Vec<u8>, DomainError> {
        Ok(self.settings.lock().unwrap().clone())
    }
    async fn import(&self, plain: Vec<u8>) -> Result<ImportReport, DomainError> {
        *self.settings.lock().unwrap() = plain;
        Ok(ImportReport { tables: 5 })
    }
}

impl ServerRestart for Fake {
    fn restart(&self) {
        self.restarts.fetch_add(1, Ordering::SeqCst);
    }
}

fn app(fake: &Arc<Fake>) -> Router {
    let state = SettingsTransferState {
        export: ExportSettings::new(fake.clone(), fake.clone()),
        import: ImportSettings::new(fake.clone(), fake.clone(), fake.clone()),
        restart_delay: Duration::ZERO,
    };
    Router::new().nest("/api/v1/settings-transfer", settings_transfer::routes(state))
}

async fn post(app: &Router, uri: &str, body: Value) -> (StatusCode, Vec<u8>) {
    let req = Request::post(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    (
        status,
        res.into_body().collect().await.unwrap().to_bytes().to_vec(),
    )
}

#[tokio::test]
async fn export_downloads_and_import_restarts() {
    let fake = Arc::new(Fake::default());
    *fake.settings.lock().unwrap() = b"db".to_vec();
    let app = app(&fake);
    let (status, body) = post(
        &app,
        "/api/v1/settings-transfer/export",
        json!({ "password": "short" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        String::from_utf8(body)
            .unwrap()
            .contains("settings_transfer_password_short")
    );
    let (status, body) = post(
        &app,
        "/api/v1/settings-transfer/export",
        json!({ "password": "long enough" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let file = serde_json::from_slice::<Value>(&body).unwrap()["file"]
        .as_str()
        .unwrap()
        .to_owned();
    let file = STANDARD.decode(file).unwrap();

    let wrong = json!({ "file": STANDARD.encode(&file), "password": "not it at all" });
    assert_eq!(
        post(&app, "/api/v1/settings-transfer/import", wrong).await.0,
        StatusCode::BAD_REQUEST
    );
    let right = json!({ "file": STANDARD.encode(&file), "password": "long enough" });
    let (status, body) = post(&app, "/api/v1/settings-transfer/import", right).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap()["tables"], 5);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(fake.restarts.load(Ordering::SeqCst), 1);
}
