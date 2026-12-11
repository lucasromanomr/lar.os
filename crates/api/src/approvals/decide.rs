use axum::extract::{Path, State};
use axum::{Extension, Json};
use lar_domain::auth::User;

use super::{ApprovalDto, ApprovalsState};
use crate::error::ApiError;

/// `POST /api/v1/account/approvals/{id}/approve`: the token may now repeat that request once.
pub async fn approve(
    State(state): State<ApprovalsState>,
    Extension(user): Extension<User>,
    Path(id): Path<i64>,
) -> Result<Json<ApprovalDto>, ApiError> {
    Ok(Json(state.decide.execute(user.id, id, true).await?.into()))
}

/// `POST /api/v1/account/approvals/{id}/deny`.
pub async fn deny(
    State(state): State<ApprovalsState>,
    Extension(user): Extension<User>,
    Path(id): Path<i64>,
) -> Result<Json<ApprovalDto>, ApiError> {
    Ok(Json(state.decide.execute(user.id, id, false).await?.into()))
}
