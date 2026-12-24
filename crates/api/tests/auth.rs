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
            role: lar_domain::auth::Role::Admin,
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
    /// Every `Set-Cookie` header, in order.
    set_cookies: Vec<String>,
    json: serde_json::Value,
}

impl Reply {
    /// The session cookie (the one scoped to `/api`).
    fn session_set(&self) -> &str {
        self.set_cookies
            .iter()
            .find(|c| c.contains("; Path=/api;"))
            .unwrap()
    }

    /// The `name=value` part of the session cookie, ready to send back as `Cookie`.
    fn cookie(&self) -> String {
        self.session_set().split(';').next().unwrap().to_owned()
    }

    /// Whether the response removes the session cookie older versions set on `Path=/`.
    fn clears_the_root_cookie(&self) -> bool {
        self.set_cookies
            .iter()
            .any(|c| c.starts_with("lar_session=;") && c.contains("; Path=/;") && c.contains("Max-Age=0"))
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
    let set_cookies = res
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|v| v.to_str().unwrap().to_owned())
        .collect();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Reply {
        status,
        set_cookies,
        json: serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    }
}

fn creds(username: &str, password: &str) -> Option<serde_json::Value> {
    Some(serde_json::json!({ "username": username, "password": password }))
}

/// A password drawn for each run, so no test carries a fixed one.
fn random_password() -> String {
    use std::hash::{BuildHasher, RandomState};
    format!("pw-{:016x}", RandomState::new().hash_one(0))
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
    let set = setup.session_set();
    for part in [
        "lar_session=",
        "HttpOnly",
        "SameSite=Strict",
        "; Path=/api;",
        "Max-Age=2592000",
    ] {
        assert!(set.contains(part), "{set}");
    }
    assert!(!set.contains("Secure"));
    assert!(setup.clears_the_root_cookie());

    let after = send(&app, "GET", "/api/v1/auth/status", Some(&setup.cookie()), None).await;
    assert_eq!(
        after.json,
        serde_json::json!({ "setupRequired": false, "user": { "username": "lucas", "role": "admin" } })
    );

    let anonymous = send(&app, "GET", "/api/v1/auth/status", None, None).await;
    assert_eq!(anonymous.json["user"], serde_json::Value::Null);
}

#[tokio::test]
async fn setup_is_refused_through_cloudflare() {
    let app = app();
    let password = random_password();
    for name in ["cf-connecting-ip", "cf-ray"] {
        let request = Request::post("/api/v1/auth/setup")
            .header(header::CONTENT_TYPE, "application/json")
            .header(name, "203.0.113.9")
            .body(Body::from(creds("lucas", &password).unwrap().to_string()))
            .unwrap();
        let res = app.clone().oneshot(request).await.unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        let body = res.into_body().collect().await.unwrap().to_bytes();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["code"], "setup_needs_local_network");
    }
    let local = send(
        &app,
        "POST",
        "/api/v1/auth/setup",
        None,
        creds("lucas", &password),
    )
    .await;
    assert_eq!(local.status, StatusCode::CREATED);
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
    assert_eq!(
        ok.json,
        serde_json::json!({ "username": "lucas", "role": "admin" })
    );
    assert!(ok.session_set().contains("Max-Age=2592000"));
    assert!(ok.clears_the_root_cookie());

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
        assert!(reply.set_cookies.is_empty());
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
    assert!(out.session_set().contains("Max-Age=0"));
    assert!(out.clears_the_root_cookie());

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

#[tokio::test]
async fn status_moves_a_signed_in_browser_to_the_api_cookie() {
    let app = app();
    let setup = send(
        &app,
        "POST",
        "/api/v1/auth/setup",
        None,
        creds("lucas", "secret-pass"),
    )
    .await;
    // A browser still holding the cookie an older version set on `Path=/`.
    let status = send(&app, "GET", "/api/v1/auth/status", Some(&setup.cookie()), None).await;
    assert_eq!(status.cookie(), setup.cookie(), "same session, new scope");
    assert!(status.clears_the_root_cookie());

    for cookie in [
        None,
        Some("lar_session=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
    ] {
        let anonymous = send(&app, "GET", "/api/v1/auth/status", cookie, None).await;
        assert!(anonymous.set_cookies.is_empty(), "no session, nothing to rescope");
    }
}
