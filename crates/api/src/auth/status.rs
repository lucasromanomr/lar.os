use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use serde::Serialize;
use ts_rs::TS;

use super::{AuthState, AuthUserDto, cookie};
use crate::error::ApiError;

/// Wire format of `GET /api/v1/auth/status`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AuthStatusDto {
    pub setup_required: bool,
    pub user: Option<AuthUserDto>,
}

/// `GET /api/v1/auth/status`. For a signed-in browser it also sets the
/// session cookie again: a cookie from before the move to `Path=/api` is
/// rescoped the next time the UI loads, without waiting for a new sign-in.
pub async fn handle(
    State(state): State<AuthState>,
    cookie::Reach(reach): cookie::Reach,
    headers: HeaderMap,
) -> Result<(Option<cookie::SetCookies>, Json<AuthStatusDto>), ApiError> {
    let token = cookie::read_token(&headers, reach);
    let status = state.status.execute(token.as_ref()).await?;
    let rescoped = token
        .filter(|_| status.user.is_some())
        .map(|token| cookie::session(&token, &headers));
    Ok((
        rescoped,
        Json(AuthStatusDto {
            setup_required: status.setup_required,
            user: status.user.map(Into::into),
        }),
    ))
}
