use axum::extract::State;
use axum::{Extension, Json};
use lar_domain::auth::User;

use super::{PasswordDto, RecoveryCodesDto, TwoFactorState};
use crate::error::ApiError;

/// `POST /api/v1/account/two-factor/recovery-codes`: after the password, new recovery
/// codes; the old ones stop working.
pub async fn handle(
    State(state): State<TwoFactorState>,
    Extension(user): Extension<User>,
    Json(body): Json<PasswordDto>,
) -> Result<Json<RecoveryCodesDto>, ApiError> {
    let recovery_codes = state.renew.execute(user.id, &body.password).await?;
    Ok(Json(RecoveryCodesDto { recovery_codes }))
}
