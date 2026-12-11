use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};
use lar_domain::auth::User;

use super::{PasswordDto, TwoFactorState};
use crate::error::ApiError;

/// `POST /api/v1/account/two-factor/off`: after the password, `204` and sign-in asks only
/// for the password again.
pub async fn handle(
    State(state): State<TwoFactorState>,
    Extension(user): Extension<User>,
    Json(body): Json<PasswordDto>,
) -> Result<StatusCode, ApiError> {
    state.turn_off.execute(user.id, &body.password).await?;
    Ok(StatusCode::NO_CONTENT)
}
