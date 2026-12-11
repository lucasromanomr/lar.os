#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::protect;
use lar_api::two_factor::{self, TwoFactorState};
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::two_factor::{
    BeginSetup, ConfirmSetup, FinishSignIn, GetTwoFactor, ListTwoFactorUsers, PendingSignIns,
    RenewRecoveryCodes, ResetTwoFactor, SecondFactorGate, TurnOffTwoFactor,
};
use lar_domain::DomainError;
use lar_domain::account::{AccountStore, Avatar, DisplayName, Profile};
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, Role, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::two_factor::{OneTimeCodes, TotpRecord, TotpSecret, TwoFactorStore};
use serde_json::{Value, json};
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

/// "123456" is the right code; every check is a new time step.
#[derive(Default)]
struct Codes(AtomicU64);
impl OneTimeCodes for Codes {
    fn new_secret(&self) -> Result<TotpSecret, DomainError> {
        Ok(TotpSecret::new("KEY".into()))
    }
    fn setup_uri(&self, s: &TotpSecret, account: &str) -> Result<String, DomainError> {
        Ok(format!("otpauth://totp/LarOS:{account}?secret={}", s.as_str()))
    }
    fn matching_step(&self, _: &TotpSecret, code: &str, _: SystemTime) -> Result<Option<u64>, DomainError> {
        Ok((code == "123456").then(|| self.0.fetch_add(1, Ordering::SeqCst)))
    }
    fn new_recovery_codes(&self) -> Result<Vec<String>, DomainError> {
        Ok((1..=10).map(|n| format!("rc-{n}")).collect())
    }
    fn recovery_hash(&self, code: &str) -> String {
        code.to_lowercase()
    }
}

/// User 1 "lucas" (password "secret-pass"), sessions and two-factor rows.
#[derive(Default)]
struct Store {
    sessions: Mutex<Vec<SessionToken>>,
    totp: Mutex<Option<(TotpSecret, bool)>>,
    recovery: Mutex<HashMap<String, bool>>,
}

fn lucas() -> User {
    User {
        id: 1,
        username: Username::parse("lucas").unwrap(),
        role: Role::Admin,
    }
}

#[async_trait]
impl UserRepository for Store {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn create_first(&self, _: &Username, _: &str) -> Result<User, DomainError> {
        Err(DomainError::Conflict("already set up".into()))
    }
    async fn find_credentials(&self, name: &Username) -> Result<Option<Credentials>, DomainError> {
        let user = lucas();
        Ok((&user.username == name).then(|| Credentials {
            user,
            password_hash: "h:secret-pass".into(),
        }))
    }
}

#[async_trait]
impl SessionStore for Store {
    async fn create(
        &self,
        token: &SessionToken,
        _: i64,
        _: SystemTime,
        _: SystemTime,
    ) -> Result<(), DomainError> {
        self.sessions.lock().unwrap().push(token.clone());
        Ok(())
    }
    async fn find_user(&self, token: &SessionToken, _: SystemTime) -> Result<Option<User>, DomainError> {
        Ok(self.sessions.lock().unwrap().contains(token).then(lucas))
    }
    async fn delete(&self, token: &SessionToken) -> Result<(), DomainError> {
        self.sessions.lock().unwrap().retain(|t| t != token);
        Ok(())
    }
}

#[async_trait]
impl AccountStore for Store {
    async fn profile(&self, _: i64) -> Result<Profile, DomainError> {
        unreachable!("not used by two-factor")
    }
    async fn set_display_name(&self, _: i64, _: Option<&DisplayName>) -> Result<(), DomainError> {
        unreachable!("not used by two-factor")
    }
    async fn set_avatar(&self, _: i64, _: Option<&Avatar>) -> Result<(), DomainError> {
        unreachable!("not used by two-factor")
    }
    async fn avatar(&self, _: i64) -> Result<Option<Avatar>, DomainError> {
        unreachable!("not used by two-factor")
    }
    async fn password_hash(&self, _: i64) -> Result<String, DomainError> {
        Ok("h:secret-pass".into())
    }
    async fn set_password_hash(&self, _: i64, _: &str) -> Result<(), DomainError> {
        unreachable!("not used by two-factor")
    }
}

#[async_trait]
impl TwoFactorStore for Store {
    async fn record(&self, _: i64) -> Result<Option<TotpRecord>, DomainError> {
        let totp = self.totp.lock().unwrap();
        Ok(totp
            .clone()
            .map(|(secret, enabled)| TotpRecord { secret, enabled }))
    }
    async fn save_pending(&self, _: i64, secret: &TotpSecret) -> Result<(), DomainError> {
        *self.totp.lock().unwrap() = Some((secret.clone(), false));
        Ok(())
    }
    async fn enable(&self, user_id: i64, hashes: &[String]) -> Result<bool, DomainError> {
        if let Some((_, enabled)) = self.totp.lock().unwrap().as_mut() {
            *enabled = true;
        }
        self.replace_recovery_codes(user_id, hashes).await?;
        Ok(true)
    }
    async fn accept_step(&self, _: i64, _: u64) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn use_recovery_code(&self, _: i64, hash: &str) -> Result<bool, DomainError> {
        let mut codes = self.recovery.lock().unwrap();
        Ok(codes
            .get_mut(hash)
            .filter(|used| !**used)
            .map(|used| *used = true)
            .is_some())
    }
    async fn replace_recovery_codes(&self, _: i64, hashes: &[String]) -> Result<(), DomainError> {
        *self.recovery.lock().unwrap() = hashes.iter().map(|h| (h.clone(), false)).collect();
        Ok(())
    }
    async fn recovery_codes_left(&self, _: i64) -> Result<u32, DomainError> {
        Ok(u32::try_from(self.recovery.lock().unwrap().values().filter(|u| !**u).count()).unwrap())
    }
    async fn disable(&self, _: i64) -> Result<bool, DomainError> {
        self.recovery.lock().unwrap().clear();
        Ok(self.totp.lock().unwrap().take().is_some())
    }
    async fn enabled_users(&self) -> Result<Vec<i64>, DomainError> {
        Ok(self
            .totp
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, on)| *on)
            .map(|_| 1)
            .collect())
    }
}

// ---- app --------------------------------------------------------------------

fn app() -> axum::Router {
    let store = Arc::new(Store::default());
    let (hasher, clock, tokens) = (
        Arc::new(PlainHasher),
        Arc::new(FixedClock),
        Arc::new(Tokens::default()),
    );
    let codes = Arc::new(Codes::default());
    let pending = PendingSignIns::default();
    let gate = SecondFactorGate::new(store.clone(), pending.clone(), tokens.clone(), clock.clone());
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
        login: Login::new(
            store.clone(),
            hasher.clone(),
            store.clone(),
            clock.clone(),
            tokens.clone(),
        )
        .with_second_factor(gate),
        logout: Logout::new(store.clone()),
        authenticate,
    };
    let state = TwoFactorState {
        status: GetTwoFactor::new(store.clone()),
        begin: BeginSetup::new(store.clone(), codes.clone(), store.clone(), hasher.clone()),
        confirm: ConfirmSetup::new(store.clone(), codes.clone(), clock.clone()),
        turn_off: TurnOffTwoFactor::new(store.clone(), store.clone(), hasher.clone()),
        renew: RenewRecoveryCodes::new(store.clone(), codes.clone(), store.clone(), hasher),
        finish: FinishSignIn::new(pending, store.clone(), codes, store.clone(), clock, tokens),
        list_users: ListTwoFactorUsers::new(store.clone()),
        reset: ResetTwoFactor::new(store),
    };
    let protected = protect(
        axum::Router::new()
            .nest(two_factor::ACCOUNT_PREFIX, two_factor::routes(state.clone()))
            .nest(two_factor::ADMIN_PREFIX, two_factor::admin_routes(state.clone())),
        auth.clone(),
    );
    axum::Router::new()
        .nest("/api/v1/auth", lar_api::auth::routes(auth))
        .nest(two_factor::PUBLIC_PREFIX, two_factor::public_routes(state))
        .merge(protected)
        .layer(MockConnectInfo(SocketAddr::from(([192, 168, 0, 10], 50000))))
}

async fn post(
    app: &axum::Router,
    uri: &str,
    cookie: Option<&str>,
    body: Value,
) -> (StatusCode, Option<String>, Value) {
    let mut req = Request::post(uri).header(header::CONTENT_TYPE, "application/json");
    if let Some(cookie) = cookie {
        req = req.header(header::COOKIE, cookie);
    }
    send(app, req.body(Body::from(body.to_string())).unwrap()).await
}

async fn get(app: &axum::Router, uri: &str, cookie: &str) -> (StatusCode, Value) {
    let req = Request::get(uri)
        .header(header::COOKIE, cookie)
        .body(Body::empty())
        .unwrap();
    let (status, _, body) = send(app, req).await;
    (status, body)
}

async fn send(app: &axum::Router, req: Request<Body>) -> (StatusCode, Option<String>, Value) {
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let cookie = res
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|v| v.to_str().unwrap().split(';').next().unwrap().to_owned())
        .find(|c| c.starts_with("lar_session=") && c.len() > "lar_session=".len());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        cookie,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn login(app: &axum::Router) -> (Option<String>, Value) {
    let body = json!({ "username": "lucas", "password": "secret-pass" });
    let (status, cookie, reply) = post(app, "/api/v1/auth/login", None, body).await;
    assert_eq!(status, StatusCode::OK);
    (cookie, reply)
}

// ---- tests ------------------------------------------------------------------

#[tokio::test]
async fn turning_it_on_makes_sign_in_ask_for_a_code() {
    let app = app();
    let (cookie, reply) = login(&app).await;
    let cookie = cookie.unwrap();
    assert_eq!(reply["username"], "lucas");

    let base = two_factor::ACCOUNT_PREFIX;
    let (status, _, err) = post(
        &app,
        &format!("{base}/setup"),
        Some(&cookie),
        json!({ "password": "x" }),
    )
    .await;
    assert_eq!(
        (status, err["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("account_wrong_password"))
    );
    let (status, _, key) = post(
        &app,
        &format!("{base}/setup"),
        Some(&cookie),
        json!({ "password": "secret-pass" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(key["secret"], "KEY");
    let (status, _, err) = post(
        &app,
        &format!("{base}/confirm"),
        Some(&cookie),
        json!({ "code": "000000" }),
    )
    .await;
    assert_eq!(
        (status, err["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("two_factor_wrong_code"))
    );
    let (status, _, codes) = post(
        &app,
        &format!("{base}/confirm"),
        Some(&cookie),
        json!({ "code": "123456" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(codes["recoveryCodes"].as_array().unwrap().len(), 10);
    let (_, status_body) = get(&app, base, &cookie).await;
    assert_eq!(status_body, json!({ "enabled": true, "recoveryCodesLeft": 10 }));

    // The password alone no longer opens a session.
    let (no_cookie, reply) = login(&app).await;
    assert!(no_cookie.is_none());
    let challenge = reply["challenge"].as_str().unwrap().to_owned();
    let body = json!({ "challenge": challenge, "code": "999999" });
    let (status, _, err) = post(&app, two_factor::PUBLIC_PREFIX, None, body).await;
    assert_eq!(
        (status, err["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("two_factor_wrong_code"))
    );
    let body = json!({ "challenge": challenge, "code": "RC-4" });
    let (status, session, user) = post(&app, two_factor::PUBLIC_PREFIX, None, body).await;
    assert_eq!(status, StatusCode::OK);
    assert!(session.is_some());
    assert_eq!(user["username"], "lucas");
}

#[tokio::test]
async fn turning_it_off_needs_the_password() {
    let app = app();
    let cookie = login(&app).await.0.unwrap();
    let base = two_factor::ACCOUNT_PREFIX;
    post(
        &app,
        &format!("{base}/setup"),
        Some(&cookie),
        json!({ "password": "secret-pass" }),
    )
    .await;
    post(
        &app,
        &format!("{base}/confirm"),
        Some(&cookie),
        json!({ "code": "123456" }),
    )
    .await;
    let (_, users) = get(&app, &format!("{}/users", two_factor::ADMIN_PREFIX), &cookie).await;
    assert_eq!(users, json!({ "userIds": [1] }));

    let (status, _, _) = post(
        &app,
        &format!("{base}/off"),
        Some(&cookie),
        json!({ "password": "nope" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _, _) = post(
        &app,
        &format!("{base}/off"),
        Some(&cookie),
        json!({ "password": "secret-pass" }),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (session, reply) = login(&app).await;
    assert!(session.is_some());
    assert_eq!(reply["username"], "lucas");
}

#[tokio::test]
async fn an_unknown_challenge_is_refused() {
    let app = app();
    let body = json!({ "challenge": "made-up", "code": "123456" });
    let (status, session, err) = post(&app, two_factor::PUBLIC_PREFIX, None, body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(session.is_none());
    assert_eq!(err["code"], "two_factor_challenge_expired");
}
