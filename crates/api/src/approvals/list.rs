use axum::extract::State;
use axum::{Extension, Json};
use lar_domain::auth::User;

use super::{ApprovalDto, ApprovalsState};
use crate::error::ApiError;

/// `GET /api/v1/account/approvals`: the signed-in user's latest requests, newest first.
pub async fn handle(
    State(state): State<ApprovalsState>,
    Extension(user): Extension<User>,
) -> Result<Json<Vec<ApprovalDto>>, ApiError> {
    let list = state.list.execute(user.id).await?;
    Ok(Json(list.into_iter().map(ApprovalDto::from).collect()))
}
