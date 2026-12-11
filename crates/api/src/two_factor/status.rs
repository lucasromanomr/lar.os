use axum::extract::State;
use axum::{Extension, Json};
use lar_domain::auth::User;
use serde::Serialize;
use ts_rs::TS;

use super::TwoFactorState;
use crate::error::ApiError;

/// Answer of `GET /api/v1/account/two-factor`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TwoFactorStatusDto {
    pub enabled: bool,
    pub recovery_codes_left: u32,
}

/// `GET /api/v1/account/two-factor`: whether sign-in asks this user for a code.
pub async fn handle(
    State(state): State<TwoFactorState>,
    Extension(user): Extension<User>,
) -> Result<Json<TwoFactorStatusDto>, ApiError> {
    let status = state.status.execute(user.id).await?;
    Ok(Json(TwoFactorStatusDto {
        enabled: status.enabled,
        recovery_codes_left: status.recovery_codes_left,
    }))
}
