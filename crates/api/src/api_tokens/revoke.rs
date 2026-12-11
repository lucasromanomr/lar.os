use axum::Extension;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::auth::User;

use super::ApiTokensState;
use crate::error::ApiError;

/// `DELETE /api/v1/account/api-tokens/{id}`: the token stops working at once.
pub async fn handle(
    State(state): State<ApiTokensState>,
    Extension(user): Extension<User>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    state.revoke.execute(user.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
