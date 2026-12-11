use axum::Extension;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::auth::User;

use super::PasskeysState;
use crate::error::ApiError;

/// `DELETE /api/v1/account/passkeys/{id}`: `204`; that passkey no longer signs in here.
pub async fn handle(
    State(state): State<PasskeysState>,
    Extension(user): Extension<User>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    state.delete.execute(user.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
