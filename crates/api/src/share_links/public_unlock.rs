use std::net::SocketAddr;

use axum::Json;
use axum::extract::{ConnectInfo, Path, State};
use axum::http::header::SET_COOKIE;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use lar_domain::share_links::ShareToken;
use serde::Deserialize;
use ts_rs::TS;

use super::{ShareLinksState, grant_cookie};
use crate::error::ApiError;

/// Body of `POST /api/public/share/{token}/unlock`.
#[derive(Deserialize, TS)]
#[ts(export)]
pub struct UnlockDto {
    pub password: String,
}

impl std::fmt::Debug for UnlockDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UnlockDto(***)")
    }
}

/// Right password: `204` and the grant cookie. Needs `ConnectInfo<SocketAddr>`
/// for the per-address attempt limit.
pub async fn handle(
    State(state): State<ShareLinksState>,
    Path(token): Path<String>,
    // shortcut: the TCP peer address, like the sign-in limiter; behind a proxy all clients share it.
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<UnlockDto>,
) -> Result<impl IntoResponse, ApiError> {
    let grant = state.unlock.execute(&token, &body.password, peer.ip()).await?;
    // The use case accepted the token, so it parses; parsing again keeps the cookie path safe.
    let link = ShareToken::parse(&token).ok_or(ApiError(lar_domain::DomainError::Unauthorized))?;
    Ok((
        StatusCode::NO_CONTENT,
        [(SET_COOKIE, grant_cookie::grant(&link, &grant, &headers))],
    ))
}
