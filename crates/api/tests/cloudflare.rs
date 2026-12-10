#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::cloudflare::{self, CloudflareState};
use lar_api::protect;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::cloudflare::{GetTunnel, RemoveTunnel, SetTunnel};
use lar_application::gateway::ProxyTrust;
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::cloudflare::{ConnectorState, TunnelConnector, TunnelStore, TunnelToken};
use serde_json::{Value, json};
use tower::ServiceExt;

const ID: &str = "6ff42ae2-765d-4adf-8112-31c55c1551ef";
const TOKEN: &str =
    "eyJhIjoiYWNjIiwidCI6IjZmZjQyYWUyLTc2NWQtNGFkZi04MTEyLTMxYzU1YzE1NTFlZiIsInMiOiJjMlZqIn0=";

#[derive(Default)]
struct Store(Mutex<Option<TunnelToken>>);

#[async_trait]
impl TunnelStore for Store {
    async fn load(&self) -> Result<Option<TunnelToken>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn save(&self, t: &TunnelToken) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Some(t.clone());
        Ok(())
    }
    async fn clear(&self) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(Default)]
struct Connector(Mutex<Option<String>>);

#[async_trait]
impl TunnelConnector for Connector {
    async fn state(&self) -> Result<ConnectorState, DomainError> {
        Ok(if self.0.lock().unwrap().is_some() {
            ConnectorState::Running
        } else {
            ConnectorState::Absent
        })
    }
    async fn start(&self, t: &TunnelToken) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Some(t.expose().to_owned());
        Ok(())
    }
    async fn stop(&self) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

fn app() -> (axum::Router, Arc<Connector>, ProxyTrust) {
    let store = Arc::new(Store::default());
    let connector = Arc::new(Connector::default());
    let trust = ProxyTrust::default();
    let state = CloudflareState {
        get_tunnel: GetTunnel::new(store.clone(), connector.clone()),
        set_tunnel: SetTunnel::new(store.clone(), connector.clone(), trust.clone()),
        remove_tunnel: RemoveTunnel::new(store, connector.clone(), trust.clone()),
    };
    let app = axum::Router::new().nest("/api/v1/cloudflare", cloudflare::routes(state));
    (app, connector, trust)
}

async fn send(app: &axum::Router, method: &str, body: Option<Value>) -> (StatusCode, String) {
    let req = Request::builder().method(method).uri("/api/v1/cloudflare/tunnel");
    let req = match body {
        Some(b) => req
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string())),
        None => req.body(Body::empty()),
    }
    .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn tunnel_lifecycle_never_returns_the_token() {
    let (app, connector, trust) = app();
    let (_, body) = send(&app, "GET", None).await;
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({ "configured": false, "tunnelId": null, "connector": "absent" })
    );

    let (status, body) = send(&app, "PUT", Some(json!({ "token": "nonsense-secret-ish" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(!body.contains("nonsense"), "input is not echoed: {body}");

    let pasted = format!("sudo cloudflared service install {TOKEN}");
    let (status, body) = send(&app, "PUT", Some(json!({ "token": pasted }))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({ "configured": true, "tunnelId": ID, "connector": "running" })
    );
    assert_eq!(connector.0.lock().unwrap().as_deref(), Some(TOKEN));
    assert!(trust.cloudflare());

    let (status, _) = send(&app, "DELETE", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(connector.0.lock().unwrap().is_none());
    assert!(!trust.cloudflare());
}

// ---- session ----------------------------------------------------------------

/// Auth ports with no users and no sessions: every protected request is anonymous.
struct NoOne;

#[async_trait]
impl UserRepository for NoOne {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn create_first(&self, _: &Username, _: &str) -> Result<User, DomainError> {
        Err(DomainError::Conflict("already set up".into()))
    }
    async fn find_credentials(&self, _: &Username) -> Result<Option<Credentials>, DomainError> {
        Ok(None)
    }
}

#[async_trait]
impl SessionStore for NoOne {
    async fn create(
        &self,
        _: &SessionToken,
        _: i64,
        _: SystemTime,
        _: SystemTime,
    ) -> Result<(), DomainError> {
        Ok(())
    }
    async fn find_user(&self, _: &SessionToken, _: SystemTime) -> Result<Option<User>, DomainError> {
        Ok(None)
    }
    async fn delete(&self, _: &SessionToken) -> Result<(), DomainError> {
        Ok(())
    }
}

#[async_trait]
impl PasswordHasher for NoOne {
    async fn hash(&self, _: &Password) -> Result<String, DomainError> {
        Ok(String::new())
    }
    async fn verify(&self, _: &str, _: Option<&str>) -> Result<bool, DomainError> {
        Ok(false)
    }
}

impl Clock for NoOne {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

impl TokenSource for NoOne {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        Ok(SessionToken::from_bytes([1; 32]))
    }
}

#[tokio::test]
async fn needs_a_session() {
    let no = Arc::new(NoOne);
    let authenticate = Authenticate::new(no.clone(), no.clone());
    let auth = AuthState {
        status: GetAuthStatus::new(no.clone(), authenticate.clone()),
        setup: SetupAdmin::new(no.clone(), no.clone(), no.clone(), no.clone(), no.clone()),
        login: Login::new(no.clone(), no.clone(), no.clone(), no.clone(), no.clone()),
        logout: Logout::new(no),
        authenticate,
    };
    let (app, connector, _) = app();
    let app = protect(app, auth);
    for method in ["GET", "PUT", "DELETE"] {
        let (status, _) = send(&app, method, Some(json!({ "token": TOKEN }))).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method}");
    }
    assert!(connector.0.lock().unwrap().is_none());
}
