use axum::Extension;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::auth::User;

use super::UsersState;
use crate::error::ApiError;

/// `DELETE /api/v1/users/{id}`: `204`; the account, its sessions and profile go.
pub async fn handle(
    State(state): State<UsersState>,
    Extension(actor): Extension<User>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    state.delete.execute(&actor, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
