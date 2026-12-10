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

pub async fn handle(
    State(state): State<AuthState>,
    headers: HeaderMap,
) -> Result<Json<AuthStatusDto>, ApiError> {
    let token = cookie::read_token(&headers);
    let status = state.status.execute(token.as_ref()).await?;
    Ok(Json(AuthStatusDto {
        setup_required: status.setup_required,
        user: status.user.map(Into::into),
    }))
}
