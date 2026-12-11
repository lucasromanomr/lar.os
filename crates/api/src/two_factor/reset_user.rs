use axum::Extension;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::auth::User;

use super::TwoFactorState;
use crate::error::ApiError;

/// `DELETE /api/v1/two-factor/users/{id}`: `204`; that user signs in with the password
/// alone until they turn two-factor on again.
pub async fn handle(
    State(state): State<TwoFactorState>,
    Extension(admin): Extension<User>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    state.reset.execute(admin.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
