use axum::extract::State;
use axum::{Extension, Json};
use lar_domain::auth::User;
use serde::Deserialize;
use ts_rs::TS;

use super::{RecoveryCodesDto, TwoFactorState};
use crate::error::ApiError;

/// Body of `POST /api/v1/account/two-factor/confirm`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConfirmCodeDto {
    pub code: String,
}

/// `POST /api/v1/account/two-factor/confirm`: the first code turns two-factor on; the
/// answer holds the recovery codes.
pub async fn handle(
    State(state): State<TwoFactorState>,
    Extension(user): Extension<User>,
    Json(body): Json<ConfirmCodeDto>,
) -> Result<Json<RecoveryCodesDto>, ApiError> {
    let recovery_codes = state.confirm.execute(user.id, &body.code).await?;
    Ok(Json(RecoveryCodesDto { recovery_codes }))
}
