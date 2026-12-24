use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::{Extension, Json};
use lar_domain::account::SessionInfo;
use lar_domain::auth::User;
use serde::Serialize;
use ts_rs::TS;

use super::{AccountState, current_session, rfc3339};
use crate::auth::Reach;
use crate::error::ApiError;

/// One open session of the signed-in user.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SessionDto {
    #[ts(type = "number")]
    pub id: i64,
    pub created_at: String,
    pub last_seen_at: String,
    pub expires_at: String,
    /// The browser's `User-Agent`, when seen; the UI turns it into "Safari on iPhone".
    pub user_agent: Option<String>,
    pub ip: Option<String>,
    /// The session making this request.
    pub current: bool,
}

impl From<SessionInfo> for SessionDto {
    fn from(s: SessionInfo) -> Self {
        Self {
            id: s.id,
            created_at: rfc3339(s.created_at),
            last_seen_at: rfc3339(s.last_seen_at),
            expires_at: rfc3339(s.expires_at),
            user_agent: s.client.user_agent,
            ip: s.client.ip.map(|ip| ip.to_string()),
            current: s.current,
        }
    }
}

/// Answer of `POST /api/v1/account/sessions/revoke-others`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RevokedSessionsDto {
    #[ts(type = "number")]
    pub revoked: u64,
}

/// `GET /api/v1/account/sessions`: the current session first, then by last use.
pub async fn list(
    State(state): State<AccountState>,
    Extension(user): Extension<User>,
    Reach(reach): Reach,
    headers: HeaderMap,
) -> Result<Json<Vec<SessionDto>>, ApiError> {
    let current = current_session(&headers, reach)?;
    let sessions = state.sessions.execute(user.id, &current).await?;
    Ok(Json(sessions.into_iter().map(SessionDto::from).collect()))
}

/// `DELETE /api/v1/account/sessions/{id}`: `204`, or `404` for an id that is not
/// one of the user's sessions.
pub async fn revoke(
    State(state): State<AccountState>,
    Extension(user): Extension<User>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    state.revoke.execute(user.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/v1/account/sessions/revoke-others`: signs out every other browser.
pub async fn revoke_others(
    State(state): State<AccountState>,
    Extension(user): Extension<User>,
    Reach(reach): Reach,
    headers: HeaderMap,
) -> Result<Json<RevokedSessionsDto>, ApiError> {
    let current = current_session(&headers, reach)?;
    let revoked = state.revoke_others.execute(user.id, &current).await?;
    Ok(Json(RevokedSessionsDto { revoked }))
}
