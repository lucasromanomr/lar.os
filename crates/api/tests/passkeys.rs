#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use axum::{Extension, Router};
use http_body_util::BodyExt;
use lar_api::passkeys::{self, PasskeysState};
use lar_application::passkeys::{
    BeginPasskeySignIn, BeginRegistration, Ceremonies, DeletePasskey, FinishRegistration, ListPasskeys,
    PasskeySignIn,
};
use lar_domain::DomainError;
use lar_domain::auth::{Clock, Role, SessionStore, SessionToken, TokenSource, User, Username};
use lar_domain::passkeys::{
    NewPasskey, Passkey, PasskeyStore, PasskeyVerifier, RelyingParty, VerifiedCredential,
};
use serde_json::{Value, json};
use tower::ServiceExt;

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

fn lucas() -> User {
    User {
        id: 1,
        username: Username::parse("lucas").unwrap(),
        role: Role::Member,
    }
}

/// Accepts client data "ok" (base64url "b2s").
struct Verifier;
impl PasskeyVerifier for Verifier {
    fn registration(
        &self,
        _: &RelyingParty,
        _: &[u8],
        client: &[u8],
        _: &[u8],
    ) -> Result<VerifiedCredential, DomainError> {
        if client != b"ok" {
            return Err(DomainError::invalid("passkeys_rejected", "no"));
        }
        Ok(VerifiedCredential {
            credential_id: b"cred".to_vec(),
            public_key: vec![1],
            sign_count: 0,
            backed_up: true,
        })
    }
    fn assertion(
        &self,
        _: &RelyingParty,
        _: &[u8],
        client: &[u8],
        _: &[u8],
        _: &[u8],
        _: &[u8],
        _: u32,
    ) -> Result<u32, DomainError> {
        if client == b"ok" {
            Ok(0)
        } else {
            Err(DomainError::invalid("passkeys_rejected", "no"))
        }
    }
}

#[derive(Default)]
struct Store {
    rows: Mutex<Vec<Passkey>>,
    sessions: Mutex<Vec<SessionToken>>,
}

#[async_trait]
impl PasskeyStore for Store {
    async fn list(&self, _: i64) -> Result<Vec<Passkey>, DomainError> {
        Ok(self.rows.lock().unwrap().clone())
    }
    async fn add(&self, new: &NewPasskey, now: SystemTime) -> Result<Passkey, DomainError> {
        let passkey = Passkey {
            id: 7,
            user_id: new.user_id,
            credential_id: new.credential_id.clone(),
            public_key: new.public_key.clone(),
            sign_count: 0,
            rp_id: new.rp_id.clone(),
            name: new.name.clone(),
            backed_up: new.backed_up,
            created_at: now,
            last_used_at: None,
        };
        self.rows.lock().unwrap().push(passkey.clone());
        Ok(passkey)
    }
    async fn find(&self, id: &[u8]) -> Result<Option<(Passkey, User)>, DomainError> {
        Ok(self
            .rows
            .lock()
            .unwrap()
            .iter()
            .find(|p| p.credential_id == id)
            .map(|p| (p.clone(), lucas())))
    }
    async fn record_use(&self, _: i64, _: u32, _: SystemTime) -> Result<(), DomainError> {
        Ok(())
    }
    async fn delete(&self, _: i64, id: i64) -> Result<bool, DomainError> {
        let mut rows = self.rows.lock().unwrap();
        let before = rows.len();
        rows.retain(|p| p.id != id);
        Ok(rows.len() < before)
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
    async fn find_user(&self, _: &SessionToken, _: SystemTime) -> Result<Option<User>, DomainError> {
        Ok(None)
    }
    async fn delete(&self, _: &SessionToken) -> Result<(), DomainError> {
        Ok(())
    }
}

fn app() -> Router {
    let store = Arc::new(Store::default());
    let (clock, tokens, verifier) = (
        Arc::new(FixedClock),
        Arc::new(Tokens::default()),
        Arc::new(Verifier),
    );
    let ceremonies = Ceremonies::default();
    let state = PasskeysState {
        list: ListPasskeys::new(store.clone()),
        delete: DeletePasskey::new(store.clone()),
        begin_registration: BeginRegistration::new(
            store.clone(),
            ceremonies.clone(),
            tokens.clone(),
            clock.clone(),
        ),
        finish_registration: FinishRegistration::new(
            store.clone(),
            verifier.clone(),
            ceremonies.clone(),
            clock.clone(),
        ),
        begin_sign_in: BeginPasskeySignIn::new(ceremonies.clone(), tokens.clone(), clock.clone()),
        sign_in: PasskeySignIn::new(store.clone(), verifier, ceremonies, store, clock, tokens),
    };
    Router::new()
        .nest(
            passkeys::ACCOUNT_PREFIX,
            passkeys::routes(state.clone()).layer(Extension(lucas())),
        )
        .nest(passkeys::PUBLIC_PREFIX, passkeys::public_routes(state))
}

async fn call(app: &Router, method: &str, uri: &str, origin: &str, body: Value) -> (StatusCode, bool, Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::ORIGIN, origin)
        .header(header::HOST, "lar.local")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let cookie = res.headers().get_all(header::SET_COOKIE).iter().any(|v| {
        v.to_str().unwrap().starts_with("lar_session=") && !v.to_str().unwrap().starts_with("lar_session=;")
    });
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        cookie,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

const ORIGIN: &str = "https://lar.local";

#[tokio::test]
async fn adds_a_passkey_and_signs_in_with_it() {
    let app = app();
    let own = passkeys::ACCOUNT_PREFIX;
    let (status, _, options) = call(
        &app,
        "POST",
        &format!("{own}/register/options"),
        ORIGIN,
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(options["rpId"], "lar.local");
    assert_eq!(options["userId"], "AAAAAAAAAAE");
    assert_eq!(options["algorithms"], json!([-7, -8, -257]));
    let body = json!({ "ceremony": options["ceremony"], "clientDataJson": "b2s", "attestationObject": "AA", "name": " Safari no iPhone " });
    let (status, _, added) = call(&app, "POST", &format!("{own}/register"), ORIGIN, body).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        (added["name"].as_str(), added["rpId"].as_str()),
        (Some("Safari no iPhone"), Some("lar.local"))
    );

    let (_, _, options) = call(
        &app,
        "POST",
        &format!("{}/options", passkeys::PUBLIC_PREFIX),
        ORIGIN,
        Value::Null,
    )
    .await;
    let answer = json!({ "ceremony": options["ceremony"], "credentialId": "Y3JlZA", "clientDataJson": "b2s",
        "authenticatorData": "AA", "signature": "AA", "userHandle": "AAAAAAAAAAE" });
    let (status, cookie, user) = call(&app, "POST", passkeys::PUBLIC_PREFIX, ORIGIN, answer).await;
    assert_eq!(status, StatusCode::OK);
    assert!(cookie);
    assert_eq!(user, json!({ "username": "lucas", "role": "member" }));

    let (status, _, _) = call(&app, "DELETE", &format!("{own}/7"), ORIGIN, Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, _, list) = call(&app, "GET", own, ORIGIN, Value::Null).await;
    assert_eq!(list, json!([]));
}

#[tokio::test]
async fn refuses_addresses_plain_http_and_other_hosts() {
    let app = app();
    let uri = format!("{}/options", passkeys::PUBLIC_PREFIX);
    let (status, _, err) = call(&app, "POST", &uri, "https://192.168.8.181", Value::Null).await;
    assert_eq!(
        (status, err["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("passkeys_need_name"))
    );
    let (_, _, err) = call(&app, "POST", &uri, "http://lar.local", Value::Null).await;
    assert_eq!(err["code"], "passkeys_need_https");
    let (status, _, _) = call(&app, "POST", &uri, "https://evil.example", Value::Null).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
