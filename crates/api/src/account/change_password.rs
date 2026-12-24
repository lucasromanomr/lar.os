use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::{Extension, Json};
use lar_domain::auth::User;
use serde::Deserialize;
use ts_rs::TS;

use super::{AccountState, current_session};
use crate::auth::Reach;
use crate::error::ApiError;

/// Body of `POST /api/v1/account/password`.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChangePasswordDto {
    pub current_password: String,
    pub new_password: String,
}

impl std::fmt::Debug for ChangePasswordDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ChangePasswordDto { *** }")
    }
}

/// `POST /api/v1/account/password`: `204` once changed; other sessions are signed out.
pub async fn handle(
    State(state): State<AccountState>,
    Extension(user): Extension<User>,
    Reach(reach): Reach,
    headers: HeaderMap,
    Json(body): Json<ChangePasswordDto>,
) -> Result<StatusCode, ApiError> {
    let current = current_session(&headers, reach)?;
    state
        .change_password
        .execute(user.id, &current, &body.current_password, &body.new_password)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
