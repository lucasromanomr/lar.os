#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with the other tests
mod support {
    pub mod no_session;
}

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use axum::routing::get;
use axum::{Extension, Router, middleware};
use http_body_util::BodyExt;
use lar_api::api_tokens::{self, ApiTokensState};
use lar_application::api_tokens::{
    AuthenticateApiToken, CreateApiToken, ListApiTokens, RevokeApiToken, SetApiTokenOptions,
};
use lar_domain::DomainError;
use lar_domain::api_tokens::{
    ApiToken, ApiTokenGrant, ApiTokenOptions, ApiTokenSecret, ApiTokenStore, NewApiToken,
};
use lar_domain::auth::{Clock, Role, SessionToken, TokenSource, User, Username};
use serde_json::{Value, json};
use tower::ServiceExt;

#[derive(Default)]
struct Tokens(Mutex<Vec<(i64, [u8; 32], ApiToken)>>);

#[async_trait]
impl ApiTokenStore for Tokens {
    async fn create(&self, new: NewApiToken, _: usize) -> Result<ApiToken, DomainError> {
        let mut all = self.0.lock().unwrap();
        let token = ApiToken {
            id: i64::try_from(all.len()).unwrap() + 1,
            name: new.name,
            scope: new.scope,
            options: new.options,
            hint: new.secret.hint(),
            created_at: new.created_at,
            expires_at: new.expires_at,
            last_used_at: None,
        };
        all.push((new.user_id, new.secret.digest(), token.clone()));
        Ok(token)
    }
    async fn list(&self, user_id: i64) -> Result<Vec<ApiToken>, DomainError> {
        let all = self.0.lock().unwrap();
        Ok(all
            .iter()
            .filter(|(u, ..)| *u == user_id)
            .map(|(.., t)| t.clone())
            .collect())
    }
    async fn revoke(&self, user_id: i64, id: i64) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let before = all.len();
        all.retain(|(u, _, t)| !(*u == user_id && t.id == id));
        if all.len() == before {
            return Err(DomainError::NotFound("token".into()));
        }
        Ok(())
    }
    async fn set_options(
        &self,
        user_id: i64,
        id: i64,
        options: ApiTokenOptions,
    ) -> Result<ApiToken, DomainError> {
        let mut all = self.0.lock().unwrap();
        let (_, _, token) = all
            .iter_mut()
            .find(|(u, _, t)| *u == user_id && t.id == id)
            .ok_or_else(|| DomainError::NotFound("token".into()))?;
        token.options = options;
        Ok(token.clone())
    }
    async fn authenticate(
        &self,
        secret: &ApiTokenSecret,
        now: SystemTime,
    ) -> Result<Option<(User, ApiTokenGrant)>, DomainError> {
        let all = self.0.lock().unwrap();
        Ok(all
            .iter()
            .find(|(_, d, t)| *d == secret.digest() && !t.expired(now))
            .map(|(u, _, t)| {
                (
                    user(*u),
                    ApiTokenGrant {
                        token_id: t.id,
                        scope: t.scope,
                        options: t.options,
                    },
                )
            }))
    }
}

fn user(id: i64) -> User {
    User {
        id,
        username: Username::parse("lucas").unwrap(),
        role: Role::Admin,
    }
}

struct Fixed;

impl Clock for Fixed {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
    }
}

#[derive(Default)]
struct Counting(Mutex<u8>);

impl TokenSource for Counting {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        let mut n = self.0.lock().unwrap();
        *n += 1;
        Ok(SessionToken::from_bytes([*n; 32]))
    }
}

fn state() -> ApiTokensState {
    let store = Arc::new(Tokens::default());
    ApiTokensState {
        list: ListApiTokens::new(store.clone()),
        create: CreateApiToken::new(store.clone(), Arc::new(Counting::default()), Arc::new(Fixed)),
        revoke: RevokeApiToken::new(store.clone()),
        set_options: SetApiTokenOptions::new(store.clone()),
        authenticate: AuthenticateApiToken::new(store, Arc::new(Fixed)),
    }
}

/// The token routes with user 1 signed in by a browser session.
fn signed_in(state: ApiTokensState) -> Router {
    Router::new()
        .nest(api_tokens::PREFIX, api_tokens::routes(state))
        .layer(Extension(user(1)))
}

/// Some protected routes behind the real token layers and a session check that knows no
/// session: only a token gets in.
fn behind_tokens(state: ApiTokensState) -> Router {
    let routes = Router::new()
        .route(
            "/api/v1/apps",
            get(|| async { "apps" }).post(|| async { "started" }),
        )
        .route("/api/v1/users", get(|| async { "users" }))
        .route_layer(middleware::from_fn(api_tokens::limit_tokens));
    api_tokens::accept_tokens(support::no_session::without_session(routes), state)
}

async fn send(app: Router, req: Request<Body>) -> (StatusCode, Value) {
    let res = app.oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

fn post_json(uri: &str, body: &Value) -> Request<Body> {
    Request::post(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

fn with_token(method: &str, uri: &str, secret: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {secret}"))
        .body(Body::empty())
        .unwrap()
}

async fn make(state: &ApiTokensState, scope: &str) -> (i64, String) {
    let body = json!({ "name": "Claude", "scope": scope, "days": 30 });
    let (status, made) = send(signed_in(state.clone()), post_json(api_tokens::PREFIX, &body)).await;
    assert_eq!(status, StatusCode::CREATED);
    (
        made["token"]["id"].as_i64().unwrap(),
        made["secret"].as_str().unwrap().to_owned(),
    )
}

#[tokio::test]
async fn makes_lists_and_revokes_tokens_without_showing_the_secret_again() {
    let state = state();
    let (id, secret) = make(&state, "read").await;
    assert!(secret.starts_with("lar_"));
    let list = Request::get(api_tokens::PREFIX).body(Body::empty()).unwrap();
    let (status, tokens) = send(signed_in(state.clone()), list).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(tokens[0]["name"], "Claude");
    assert_eq!(tokens[0]["scope"], "read");
    assert!(tokens[0]["expiresAt"].is_string());
    assert!(!tokens.to_string().contains(&secret));
    assert_eq!(tokens[0]["hint"], secret[secret.len() - 4..]);
    let uri = format!("{}/{id}", api_tokens::PREFIX);
    let del = || Request::delete(&uri).body(Body::empty()).unwrap();
    assert_eq!(
        send(signed_in(state.clone()), del()).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(send(signed_in(state), del()).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn turns_simulation_and_ask_before_every_change_on_and_off() {
    let state = state();
    let (id, _) = make(&state, "act").await;
    let uri = format!("{}/{id}", api_tokens::PREFIX);
    let patch = |body: Value| {
        Request::patch(&uri)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    let (status, token) = send(
        signed_in(state.clone()),
        patch(json!({ "simulate": true, "confirmAll": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(token["simulate"], true);
    assert_eq!(token["confirmAll"], false);
    let other = format!("{}/99", api_tokens::PREFIX);
    let missing = Request::patch(&other)
        .header("content-type", "application/json")
        .body(Body::from(
            json!({ "simulate": false, "confirmAll": true }).to_string(),
        ))
        .unwrap();
    assert_eq!(send(signed_in(state), missing).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn rejects_bad_names_and_lifetimes() {
    let state = state();
    for (body, code) in [
        (
            json!({ "name": " ", "scope": "read", "days": null }),
            "api_token_name_empty",
        ),
        (
            json!({ "name": "x", "scope": "act", "days": 400 }),
            "api_token_lifetime",
        ),
    ] {
        let (status, err) = send(signed_in(state.clone()), post_json(api_tokens::PREFIX, &body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(err["code"], code);
    }
}

#[tokio::test]
async fn a_read_token_reads_but_does_not_act() {
    let state = state();
    let (_, secret) = make(&state, "read").await;
    let app = behind_tokens(state);
    let (status, _) = send(app.clone(), with_token("GET", "/api/v1/apps", &secret)).await;
    assert_eq!(status, StatusCode::OK);
    let (status, err) = send(app, with_token("POST", "/api/v1/apps", &secret)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(err["code"], "api_token_read_only");
}

#[tokio::test]
async fn an_act_token_acts_but_never_reaches_accounts() {
    let state = state();
    let (_, secret) = make(&state, "act").await;
    let app = behind_tokens(state);
    let (status, _) = send(app.clone(), with_token("POST", "/api/v1/apps", &secret)).await;
    assert_eq!(status, StatusCode::OK);
    let (status, err) = send(app, with_token("GET", "/api/v1/users", &secret)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(err["code"], "api_token_area_closed");
}

#[tokio::test]
async fn unknown_or_revoked_tokens_and_no_token_get_401() {
    let state = state();
    let (id, secret) = make(&state, "act").await;
    let app = behind_tokens(state.clone());
    let forged = ApiTokenSecret::from_bytes([200; 32]).reveal();
    for bad in [forged.as_str(), "not-a-lar-token"] {
        let (status, _) = send(app.clone(), with_token("GET", "/api/v1/apps", bad)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{bad}");
    }
    let none = Request::get("/api/v1/apps").body(Body::empty()).unwrap();
    assert_eq!(send(app.clone(), none).await.0, StatusCode::UNAUTHORIZED);
    let del = Request::delete(format!("{}/{id}", api_tokens::PREFIX))
        .body(Body::empty())
        .unwrap();
    send(signed_in(state), del).await;
    let (status, _) = send(app, with_token("GET", "/api/v1/apps", &secret)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_bad_bearer_never_falls_back_to_the_session_cookie() {
    let state = state();
    // Here any cookie counts as a valid session, so only the token layer can refuse.
    let routes = Router::new().route("/api/v1/apps", get(|| async { "apps" }));
    let cookie_ok = routes.route_layer(middleware::from_fn(
        |mut req: axum::extract::Request, next: middleware::Next| async move {
            if req.extensions().get::<User>().is_none() && req.headers().contains_key(header::COOKIE) {
                req.extensions_mut().insert(user(1));
            }
            next.run(req).await
        },
    ));
    let app = api_tokens::accept_tokens(cookie_ok, state);
    let with_cookie = |bearer: &str| {
        Request::get("/api/v1/apps")
            .header(header::COOKIE, "lar_session=x")
            .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
            .body(Body::empty())
            .unwrap()
    };
    let forged = ApiTokenSecret::from_bytes([201; 32]).reveal();
    assert_eq!(
        send(app.clone(), with_cookie(&forged)).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        send(app.clone(), with_cookie("garbage")).await.0,
        StatusCode::UNAUTHORIZED
    );
    let cookie_only = Request::get("/api/v1/apps")
        .header(header::COOKIE, "lar_session=x")
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(app, cookie_only).await.0, StatusCode::OK);
}
