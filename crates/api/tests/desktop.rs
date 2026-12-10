#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::desktop::{self, DesktopState};
use lar_api::protect;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::desktop::{GetDesktopLayout, SaveDesktopLayout};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::desktop::{DesktopLayout, DesktopLayoutStore, MAX_COORDINATE};
use serde_json::{Value, json};
use tower::ServiceExt;

#[derive(Default)]
struct Layout(Mutex<DesktopLayout>);

#[async_trait]
impl DesktopLayoutStore for Layout {
    async fn load(&self) -> Result<DesktopLayout, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn save(&self, layout: &DesktopLayout) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = layout.clone();
        Ok(())
    }
}

fn state() -> DesktopState {
    let store = Arc::new(Layout::default());
    DesktopState {
        get: GetDesktopLayout::new(store.clone()),
        save: SaveDesktopLayout::new(store),
    }
}

fn app(state: DesktopState) -> axum::Router {
    axum::Router::new().nest("/api/v1/desktop", desktop::routes(state))
}

async fn send(app: &axum::Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(v) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn saves_and_returns_the_layout() {
    let app = app(state());
    let (status, json) = send(&app, "GET", "/api/v1/desktop/layout", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json, json!({ "items": [] }));

    let layout =
        json!({ "items": [{ "id": "app:jellyfin", "x": 120, "y": 40 }, { "id": "link:3", "x": 0, "y": 0 }] });
    let (status, json) = send(&app, "PUT", "/api/v1/desktop/layout", Some(layout.clone())).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json, layout);
    let (_, json) = send(&app, "GET", "/api/v1/desktop/layout", None).await;
    assert_eq!(json, layout);
}

#[tokio::test]
async fn refuses_bad_layouts() {
    let app = app(state());
    for bad in [
        json!({ "items": [{ "id": "../etc", "x": 0, "y": 0 }] }),
        json!({ "items": [{ "id": "a", "x": MAX_COORDINATE + 1, "y": 0 }] }),
        json!({ "items": [{ "id": "a", "x": 0, "y": 0 }, { "id": "a", "x": 1, "y": 1 }] }),
    ] {
        let (status, json) = send(&app, "PUT", "/api/v1/desktop/layout", Some(bad.clone())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
        assert_eq!(json["code"], "invalid");
    }
    let (status, _) = send(
        &app,
        "PUT",
        "/api/v1/desktop/layout",
        Some(json!({ "items": [{ "id": "a", "x": -1, "y": 0 }] })),
    )
    .await;
    assert!(status.is_client_error());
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
    let app = protect(app(state()), auth);
    for (method, body) in [("GET", None), ("PUT", Some(json!({ "items": [] })))] {
        let (status, json) = send(&app, method, "/api/v1/desktop/layout", body).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method}");
        assert_eq!(json["code"], "unauthorized");
    }
}
