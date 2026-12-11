#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::ddns::{self, DdnsState};
use lar_application::ddns::{DdnsDeps, GetDdns, RemoveDdns, SaveDdns, SyncDdns};
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::ddns::{DdnsConfig, DdnsStatus, DdnsStore, DdnsUpdater, PublicIp};
use lar_domain::notifications::{NewNotification, Notifier};
use serde_json::{Value, json};
use tower::ServiceExt;

#[derive(Default)]
struct Fake {
    saved: Mutex<Option<(DdnsConfig, DdnsStatus)>>,
    sent: Mutex<Vec<String>>,
}

#[async_trait]
impl DdnsStore for Fake {
    async fn get(&self) -> Result<Option<(DdnsConfig, DdnsStatus)>, DomainError> {
        Ok(self.saved.lock().unwrap().clone())
    }
    async fn save(&self, c: &DdnsConfig) -> Result<(), DomainError> {
        *self.saved.lock().unwrap() = Some((c.clone(), DdnsStatus::default()));
        Ok(())
    }
    async fn clear(&self) -> Result<(), DomainError> {
        *self.saved.lock().unwrap() = None;
        Ok(())
    }
    async fn record(&self, s: &DdnsStatus) -> Result<(), DomainError> {
        if let Some((_, st)) = self.saved.lock().unwrap().as_mut() {
            *st = s.clone();
        }
        Ok(())
    }
}

#[async_trait]
impl PublicIp for Fake {
    async fn current(&self) -> Result<IpAddr, DomainError> {
        Ok("203.0.113.7".parse().unwrap())
    }
}

#[async_trait]
impl DdnsUpdater for Fake {
    async fn update(&self, c: &DdnsConfig, ip: IpAddr) -> Result<(), DomainError> {
        self.sent.lock().unwrap().push(format!("{} {ip}", c.full_name()));
        Ok(())
    }
}

#[async_trait]
impl Notifier for Fake {
    async fn notify(&self, _: NewNotification) {}
}

impl Clock for Fake {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

fn app(fake: Arc<Fake>) -> Router {
    let deps = DdnsDeps {
        store: fake.clone(),
        public_ip: fake.clone(),
        updater: fake.clone(),
        notifier: fake.clone(),
        clock: fake,
    };
    let state = DdnsState {
        get: GetDdns::new(deps.clone()),
        save: SaveDdns::new(deps.clone()),
        remove: RemoveDdns::new(deps.clone()),
        sync: SyncDdns::new(deps),
    };
    Router::new().nest("/api/v1/ddns", ddns::routes(state))
}

async fn call(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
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
async fn save_updates_at_once_and_never_returns_the_secret() {
    let fake = Arc::new(Fake::default());
    let app = app(fake.clone());
    assert_eq!(
        call(&app, "GET", "/api/v1/ddns", None).await,
        (StatusCode::OK, Value::Null)
    );
    let body = json!({ "provider": "duckdns", "hostname": "casa", "secret": "s3cret", "enabled": true });
    let (status, got) = call(&app, "PUT", "/api/v1/ddns", Some(body)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(got["fullName"], "casa.duckdns.org");
    assert_eq!(got["status"]["ip"], "203.0.113.7");
    assert_eq!(got["status"]["updatedAt"], "1970-01-01T00:00:00Z");
    assert!(!got.to_string().contains("s3cret"));
    let (status, _) = call(&app, "POST", "/api/v1/ddns/update", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fake.sent.lock().unwrap().len(), 2);
    assert_eq!(
        call(&app, "DELETE", "/api/v1/ddns", None).await.0,
        StatusCode::NO_CONTENT
    );
}

#[tokio::test]
async fn bad_input_gets_a_rule_code() {
    let app = app(Arc::new(Fake::default()));
    let body = json!({ "provider": "custom", "secret": "http://x/{ip}", "enabled": true });
    let (status, got) = call(&app, "PUT", "/api/v1/ddns", Some(body)).await;
    assert_eq!(
        (status, got["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("ddns_link_invalid"))
    );
    let (status, _) = call(&app, "POST", "/api/v1/ddns/update", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
