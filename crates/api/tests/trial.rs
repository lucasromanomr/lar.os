#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

//! Trial mode (`LAR_TRIAL`): `trial::guard` refuses machine-wide writes with
//! 403 `trial_mode` and lets everything else through. Every feature route is
//! stood in for by a handler that answers 200, so these tests only see the guard.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::routing::any;
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::{protect, trial};
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use serde_json::Value;
use tower::ServiceExt;

/// Machine-wide writes, as each feature routes them.
const REFUSED: &[(Method, &str)] = &[
    (Method::POST, "/api/v1/network/wifi/connect"),
    (Method::POST, "/api/v1/network/wifi/disconnect"),
    (Method::DELETE, "/api/v1/network/wifi/networks/Home"),
    (Method::PUT, "/api/v1/network/wifi/enabled"),
    (Method::PUT, "/api/v1/network/primary"),
    (Method::POST, "/api/v1/network/confirm"),
    (Method::POST, "/api/v1/power/restart"),
    (Method::POST, "/api/v1/power/shutdown"),
    (Method::PUT, "/api/v1/power/schedule"),
    (Method::POST, "/api/v1/shares"),
    (Method::PATCH, "/api/v1/shares/1"),
    (Method::DELETE, "/api/v1/shares/1"),
    (Method::PUT, "/api/v1/shares/users/lucas/password"),
    (Method::PUT, "/api/v1/shares/time-machine"),
    (Method::POST, "/api/v1/shares/setup"),
];

/// Reads and writes that stay inside LarOS's own data.
const ALLOWED: &[(Method, &str)] = &[
    (Method::GET, "/api/v1/network/status"),
    (Method::POST, "/api/v1/network/wifi/scan"),
    (Method::GET, "/api/v1/power/schedule"),
    (Method::POST, "/api/v1/power/wol/devices"),
    (Method::POST, "/api/v1/power/wol/devices/1/wake"),
    (Method::PUT, "/api/v1/power/energy/settings"),
    (Method::GET, "/api/v1/shares"),
    (Method::GET, "/api/v1/shares/time-machine"),
    (Method::PATCH, "/api/v1/settings"),
    (Method::POST, "/api/v1/files/upload"),
];

/// One router per feature prefix, nested like `lar_api::router` does, so the
/// guard sees the same full paths as in production.
fn routes() -> Router {
    let ok = || {
        Router::new()
            .route("/", any(|| async { "ok" }))
            .route("/{*rest}", any(|| async { "ok" }))
    };
    ["network", "power", "shares", "settings", "files"]
        .into_iter()
        .fold(Router::new(), |router, feature| {
            router.nest(&format!("/api/v1/{feature}"), ok())
        })
}

async fn call(app: &Router, method: &Method, uri: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(request).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn trial_mode_refuses_machine_wide_writes() {
    let app = trial::guard(routes());
    for (method, uri) in REFUSED {
        let (status, body) = call(&app, method, uri).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {uri}");
        assert_eq!(body["code"], "trial_mode", "{method} {uri}");
        assert_eq!(
            body["error"],
            "disabled in trial mode to protect the existing installation"
        );
    }
}

#[tokio::test]
async fn trial_mode_lets_everything_else_through() {
    let app = trial::guard(routes());
    for (method, uri) in ALLOWED {
        let (status, _) = call(&app, method, uri).await;
        assert_eq!(status, StatusCode::OK, "{method} {uri}");
    }
}

#[tokio::test]
async fn without_trial_mode_nothing_is_refused() {
    let app = routes();
    for (method, uri) in REFUSED.iter().chain(ALLOWED) {
        let (status, _) = call(&app, method, uri).await;
        assert_eq!(status, StatusCode::OK, "{method} {uri}");
    }
}

#[tokio::test]
async fn the_session_is_checked_before_the_trial_rules() {
    let n = Arc::new(Nobody);
    let authenticate = Authenticate::new(n.clone(), n.clone());
    let auth = AuthState {
        status: GetAuthStatus::new(n.clone(), authenticate.clone()),
        setup: SetupAdmin::new(n.clone(), n.clone(), n.clone(), n.clone(), n.clone()),
        login: Login::new(n.clone(), n.clone(), n.clone(), n.clone(), n.clone()),
        logout: Logout::new(n),
        authenticate,
    };
    let app = protect(trial::guard(routes()), auth);
    let (status, body) = call(&app, &Method::POST, "/api/v1/power/restart").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["code"], "unauthorized");
}

// ---- fake auth ports: nobody is signed in ------------------------------------

struct Nobody;

impl Clock for Nobody {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000)
    }
}
impl TokenSource for Nobody {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        Ok(SessionToken::from_bytes([7; 32]))
    }
}
#[async_trait]
impl PasswordHasher for Nobody {
    async fn hash(&self, _: &Password) -> Result<String, DomainError> {
        Ok(String::new())
    }
    async fn verify(&self, _: &str, _: Option<&str>) -> Result<bool, DomainError> {
        Ok(false)
    }
}
#[async_trait]
impl UserRepository for Nobody {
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
impl SessionStore for Nobody {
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
