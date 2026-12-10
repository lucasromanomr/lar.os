#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{Request, StatusCode, header};
use axum::routing::get;
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::protect;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use tower::ServiceExt;

// ---- fake ports -------------------------------------------------------------

struct FixedClock;
impl Clock for FixedClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000)
    }
}

#[derive(Default)]
struct Tokens(Mutex<u8>);
impl TokenSource for Tokens {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        let mut n = self.0.lock().unwrap();
        *n += 1;
        Ok(SessionToken::from_bytes([*n; 32]))
    }
}

struct PlainHasher;
#[async_trait]
impl PasswordHasher for PlainHasher {
    async fn hash(&self, p: &Password) -> Result<String, DomainError> {
        Ok(format!("h:{}", p.as_str()))
    }
    async fn verify(&self, p: &str, hash: Option<&str>) -> Result<bool, DomainError> {
        Ok(hash == Some(format!("h:{p}").as_str()))
    }
}

#[derive(Default)]
struct Store {
    users: Mutex<Vec<Credentials>>,
    sessions: Mutex<Vec<(SessionToken, i64)>>,
}

#[async_trait]
impl UserRepository for Store {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(!self.users.lock().unwrap().is_empty())
    }
    async fn create_first(&self, username: &Username, hash: &str) -> Result<User, DomainError> {
        let mut users = self.users.lock().unwrap();
        if !users.is_empty() {
            return Err(DomainError::Conflict("already set up".into()));
        }
        let user = User {
            id: 1,
            username: username.clone(),
        };
        users.push(Credentials {
            user: user.clone(),
            password_hash: hash.into(),
        });
        Ok(user)
    }
    async fn find_credentials(&self, username: &Username) -> Result<Option<Credentials>, DomainError> {
        let users = self.users.lock().unwrap();
        Ok(users.iter().find(|c| &c.user.username == username).cloned())
    }
}

#[async_trait]
impl SessionStore for Store {
    async fn create(
        &self,
        token: &SessionToken,
        user_id: i64,
        _now: SystemTime,
        _expires_at: SystemTime,
    ) -> Result<(), DomainError> {
        self.sessions.lock().unwrap().push((token.clone(), user_id));
        Ok(())
    }
    async fn find_user(&self, token: &SessionToken, _now: SystemTime) -> Result<Option<User>, DomainError> {
        let sessions = self.sessions.lock().unwrap();
        let Some((_, id)) = sessions.iter().find(|(t, _)| t == token) else {
            return Ok(None);
        };
        let users = self.users.lock().unwrap();
        Ok(users.iter().find(|c| c.user.id == *id).map(|c| c.user.clone()))
    }
    async fn delete(&self, token: &SessionToken) -> Result<(), DomainError> {
        self.sessions.lock().unwrap().retain(|(t, _)| t != token);
        Ok(())
    }
}

fn app() -> axum::Router {
    let store = Arc::new(Store::default());
    let hasher = Arc::new(PlainHasher);
    let clock = Arc::new(FixedClock);
    let tokens = Arc::new(Tokens::default());
    let authenticate = Authenticate::new(store.clone(), clock.clone());
    let auth = AuthState {
        status: GetAuthStatus::new(store.clone(), authenticate.clone()),
        setup: SetupAdmin::new(
            store.clone(),
            hasher.clone(),
            store.clone(),
            clock.clone(),
            tokens.clone(),
        ),
        login: Login::new(store.clone(), hasher, store.clone(), clock, tokens),
        logout: Logout::new(store),
        authenticate,
    };
    // A stand-in protected route: these tests are about the session check, not any feature.
    let protected = protect(
        axum::Router::new().route("/api/v1/ping", get(|| async { "pong" })),
        auth.clone(),
    );
    axum::Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .nest("/api/v1/auth", lar_api::auth::routes(auth))
        .merge(protected)
        .layer(MockConnectInfo(SocketAddr::from(([192, 168, 0, 10], 50000))))
}

// ---- request helpers --------------------------------------------------------

struct Reply {
    status: StatusCode,
    set_cookie: Option<String>,
    json: serde_json::Value,
}

impl Reply {
    /// The `name=value` part of `Set-Cookie`, ready to send back as `Cookie`.
    fn cookie(&self) -> String {
        let set = self.set_cookie.as_deref().unwrap();
        set.split(';').next().unwrap().to_owned()
    }
}

async fn send(
    app: &axum::Router,
    method: &str,
    uri: &str,
    cookie: Option<&str>,
    body: Option<serde_json::Value>,
) -> Reply {
    let mut req = Request::builder().method(method).uri(uri);
    if let Some(c) = cookie {
        req = req.header(header::COOKIE, c);
    }
    let body = match body {
        Some(json) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let set_cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .map(|v| v.to_str().unwrap().to_owned());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Reply {
        status,
        set_cookie,
        json: serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    }
}

fn creds(username: &str, password: &str) -> Option<serde_json::Value> {
    Some(serde_json::json!({ "username": username, "password": password }))
}

// ---- tests ------------------------------------------------------------------

#[tokio::test]
async fn setup_sets_cookie_and_status_sees_the_user() {
    let app = app();
    let before = send(&app, "GET", "/api/v1/auth/status", None, None).await;
    assert_eq!(before.status, StatusCode::OK);
    assert_eq!(
        before.json,
        serde_json::json!({ "setupRequired": true, "user": null })
    );

    let setup = send(
        &app,
        "POST",
        "/api/v1/auth/setup",
        None,
        creds("Lucas", "secret-pass"),
    )
    .await;
    assert_eq!(setup.status, StatusCode::CREATED);
    assert_eq!(setup.json["username"], "lucas");
    let set = setup.set_cookie.clone().unwrap();
    for part in [
        "lar_session=",
        "HttpOnly",
        "SameSite=Strict",
        "Path=/",
        "Max-Age=2592000",
    ] {
        assert!(set.contains(part), "{set}");
    }
    assert!(!set.contains("Secure"));

    let after = send(&app, "GET", "/api/v1/auth/status", Some(&setup.cookie()), None).await;
    assert_eq!(
        after.json,
        serde_json::json!({ "setupRequired": false, "user": { "username": "lucas" } })
    );

    let anonymous = send(&app, "GET", "/api/v1/auth/status", None, None).await;
    assert_eq!(anonymous.json["user"], serde_json::Value::Null);
}

#[tokio::test]
async fn setup_rejects_bad_input_and_runs_once() {
    let app = app();
    let bad = send(&app, "POST", "/api/v1/auth/setup", None, creds("lucas", "short")).await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    assert_eq!(bad.json["code"], "invalid");

    send(
        &app,
        "POST",
        "/api/v1/auth/setup",
        None,
        creds("lucas", "secret-pass"),
    )
    .await;
    let again = send(
        &app,
        "POST",
        "/api/v1/auth/setup",
        None,
        creds("other", "secret-pass"),
    )
    .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.json["code"], "conflict");
}

#[tokio::test]
async fn login_ok_and_failure() {
    let app = app();
    send(
        &app,
        "POST",
        "/api/v1/auth/setup",
        None,
        creds("lucas", "secret-pass"),
    )
    .await;

    let ok = send(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        creds("lucas", "secret-pass"),
    )
    .await;
    assert_eq!(ok.status, StatusCode::OK);
    assert_eq!(ok.json, serde_json::json!({ "username": "lucas" }));
    assert!(ok.set_cookie.is_some());

    let wrong = send(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        creds("lucas", "wrong-pass"),
    )
    .await;
    let unknown = send(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        creds("ghost", "secret-pass"),
    )
    .await;
    for reply in [wrong, unknown] {
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
        assert_eq!(reply.json["code"], "unauthorized");
        assert!(reply.set_cookie.is_none());
    }
}

#[tokio::test]
async fn too_many_failures_get_429() {
    let app = app();
    send(
        &app,
        "POST",
        "/api/v1/auth/setup",
        None,
        creds("lucas", "secret-pass"),
    )
    .await;
    for _ in 0..5 {
        let r = send(
            &app,
            "POST",
            "/api/v1/auth/login",
            None,
            creds("lucas", "wrong-pass"),
        )
        .await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }
    let limited = send(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        creds("lucas", "secret-pass"),
    )
    .await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.json["code"], "rate_limited");
}

#[tokio::test]
async fn logout_ends_the_session() {
    let app = app();
    let setup = send(
        &app,
        "POST",
        "/api/v1/auth/setup",
        None,
        creds("lucas", "secret-pass"),
    )
    .await;
    let cookie = setup.cookie();

    let out = send(&app, "POST", "/api/v1/auth/logout", Some(&cookie), None).await;
    assert_eq!(out.status, StatusCode::NO_CONTENT);
    assert!(out.set_cookie.unwrap().contains("Max-Age=0"));

    let status = send(&app, "GET", "/api/v1/auth/status", Some(&cookie), None).await;
    assert_eq!(status.json["user"], serde_json::Value::Null);
    let protected = send(&app, "GET", "/api/v1/ping", Some(&cookie), None).await;
    assert_eq!(protected.status, StatusCode::UNAUTHORIZED);

    // Without any cookie it still succeeds.
    let again = send(&app, "POST", "/api/v1/auth/logout", None, None).await;
    assert_eq!(again.status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn protected_routes_need_a_session() {
    let app = app();
    let none = send(&app, "GET", "/api/v1/ping", None, None).await;
    assert_eq!(none.status, StatusCode::UNAUTHORIZED);
    assert_eq!(none.json["code"], "unauthorized");
    assert!(none.json["error"].is_string());

    let forged = send(
        &app,
        "GET",
        "/api/v1/ping",
        Some("lar_session=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
        None,
    )
    .await;
    assert_eq!(forged.status, StatusCode::UNAUTHORIZED);

    let setup = send(
        &app,
        "POST",
        "/api/v1/auth/setup",
        None,
        creds("lucas", "secret-pass"),
    )
    .await;
    let ok = send(&app, "GET", "/api/v1/ping", Some(&setup.cookie()), None).await;
    assert_eq!(ok.status, StatusCode::OK);

    let health = send(&app, "GET", "/api/health", None, None).await;
    assert_eq!(health.status, StatusCode::OK);
}

#[tokio::test]
async fn malformed_bodies_get_the_json_error_envelope() {
    let app = app();
    for uri in ["/api/v1/auth/setup", "/api/v1/auth/login"] {
        let missing = send(
            &app,
            "POST",
            uri,
            None,
            Some(serde_json::json!({ "username": "lucas" })),
        )
        .await;
        assert_eq!(missing.status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(missing.json["code"], "invalid", "{uri}");
        let no_body = send(&app, "POST", uri, None, None).await;
        assert_eq!(no_body.status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(no_body.json["code"], "invalid", "{uri}");
    }
}
