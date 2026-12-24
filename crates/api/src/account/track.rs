use std::net::SocketAddr;

use axum::Router;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::header::USER_AGENT;
use axum::middleware::{self, Next};
use axum::response::Response;
use lar_domain::account::SessionClient;

use super::AccountState;

/// Wraps the signed-in routes so each request records when and from which browser its
/// session was used (written at most once a minute). Goes inside `protect`, so only
/// requests with a valid session reach it.
pub fn track_sessions(routes: Router, state: AccountState) -> Router {
    routes.route_layer(middleware::from_fn_with_state(state, record))
}

async fn record(State(state): State<AccountState>, req: Request, next: Next) -> Response {
    if let Some(token) = crate::auth::read_token(req.headers(), crate::auth::Reach::of(req.extensions())) {
        let agent = req.headers().get(USER_AGENT).and_then(|v| v.to_str().ok());
        // shortcut: the TCP peer; behind the Cloudflare connector it is the local
        // address. Use the trusted forwarded address when the gateway hands it over.
        let ip = req
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ConnectInfo(addr)| addr.ip());
        // The list of sessions is a nicety: a failed write never fails the request.
        if let Err(e) = state.touch.execute(&token, SessionClient::new(agent, ip)).await {
            tracing::warn!(error = %e, "could not record session use");
        }
    }
    next.run(req).await
}
