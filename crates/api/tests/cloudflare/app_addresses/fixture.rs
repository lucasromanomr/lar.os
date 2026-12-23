//! Authenticated requests and genuine API middleware for the settings tests.

use super::super::*;
use super::{LAR, PATH};
use axum::{Router, middleware};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lar_api::{api_tokens, approvals, auth, trial};
use lar_domain::auth::Role;

struct Session(Role);

#[async_trait]
impl SessionStore for Session {
    async fn create(
        &self,
        _: &SessionToken,
        _: i64,
        _: SystemTime,
        _: SystemTime,
    ) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn find_user(&self, token: &SessionToken, _: SystemTime) -> Result<Option<User>, DomainError> {
        Ok((token.as_bytes() == &[19; 32]).then(|| User {
            id: 1,
            username: Username::parse("home").unwrap(),
            role: self.0,
        }))
    }
    async fn delete(&self, _: &SessionToken) -> Result<(), DomainError> {
        unimplemented!()
    }
}

fn signed_in(role: Role) -> AuthState {
    let ports = Arc::new(NoOne);
    let session = Arc::new(Session(role));
    let authenticate = Authenticate::new(session.clone(), ports.clone());
    AuthState {
        status: GetAuthStatus::new(ports.clone(), authenticate.clone()),
        setup: SetupAdmin::new(
            ports.clone(),
            ports.clone(),
            session.clone(),
            ports.clone(),
            ports.clone(),
        ),
        login: Login::new(
            ports.clone(),
            ports.clone(),
            session.clone(),
            ports.clone(),
            ports,
        ),
        logout: Logout::new(session),
        authenticate,
    }
}

pub(super) fn layers(
    w: &World,
    role: Role,
    in_trial: bool,
) -> (Router, api_tokens::ApiTokensState, approvals::ApprovalsState) {
    let tokens = api_token_state::state();
    let approvals = approval_state::state();
    let routes = w.app.clone();
    let routes = if in_trial { trial::guard(routes) } else { routes };
    let routes = routes
        .merge(Router::new().nest(approvals::PREFIX, approvals::routes(approvals.clone())))
        .route_layer(middleware::from_fn_with_state(
            approvals.clone(),
            approvals::hold_sensitive,
        ))
        .route_layer(middleware::from_fn(auth::limit_members))
        .route_layer(middleware::from_fn(api_tokens::limit_tokens));
    let protected = api_tokens::accept_tokens(protect(routes, signed_in(role)), tokens.clone());
    (protected, tokens, approvals)
}

pub(super) fn request(method: &str, body: Option<Value>) -> Request<Body> {
    let req = Request::builder()
        .method(method)
        .uri(PATH)
        .header(header::HOST, LAR);
    browser(req, body)
}

pub(super) fn browser(req: axum::http::request::Builder, body: Option<Value>) -> Request<Body> {
    body_with(
        req.header(
            header::COOKIE,
            format!("lar_session={}", URL_SAFE_NO_PAD.encode([19; 32])),
        ),
        body,
    )
}

pub(super) fn body_with(req: axum::http::request::Builder, body: Option<Value>) -> Request<Body> {
    match body {
        Some(body) => req
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string())),
        None => req.body(Body::empty()),
    }
    .unwrap()
}

pub(super) async fn send_request(app: &Router, req: Request<Body>) -> (StatusCode, Value) {
    let r = app.clone().oneshot(req).await.unwrap();
    let status = r.status();
    let bytes = r.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

pub(super) async fn published(app: &Router) {
    assert_eq!(
        send_request(
            app,
            browser(
                Request::put("/api/v1/cloudflare/tunnel"),
                Some(json!({"token": TOKEN}))
            )
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        send_request(
            app,
            browser(
                Request::post("/api/v1/cloudflare/publications"),
                Some(json!({"hostname": LAR}))
            )
        )
        .await
        .0,
        StatusCode::CREATED
    );
}
