use std::net::SocketAddr;

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{ConnectInfo, State};
use axum::http::HeaderMap;
use axum::http::header::SET_COOKIE;
use axum::response::IntoResponse;

use super::{AuthState, AuthUserDto, CredentialsDto, cookie};
use crate::error::ApiError;

/// `POST /api/v1/auth/login`. Needs the server to provide `ConnectInfo<SocketAddr>`.
pub async fn handle(
    State(state): State<AuthState>,
    // shortcut: the TCP peer address; behind a reverse proxy every client shares the
    // proxy's limit. Read a trusted forwarded header when the proxy setup lands (stage 5).
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<CredentialsDto>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(body) = body?;
    let signed_in = state
        .login
        .execute(&body.username, &body.password, peer.ip())
        .await?;
    Ok((
        [(SET_COOKIE, cookie::session(&signed_in.token, &headers))],
        Json(AuthUserDto::from(signed_in.user)),
    ))
}
