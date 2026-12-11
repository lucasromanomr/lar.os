use axum::extract::State;
use axum::{Extension, Json};
use lar_domain::auth::User;

use super::{ApiTokenDto, ApiTokensState};
use crate::error::ApiError;

/// `GET /api/v1/account/api-tokens`: one's own tokens, newest first.
pub async fn handle(
    State(state): State<ApiTokensState>,
    Extension(user): Extension<User>,
) -> Result<Json<Vec<ApiTokenDto>>, ApiError> {
    let tokens = state.list.execute(user.id).await?;
    Ok(Json(tokens.into_iter().map(ApiTokenDto::from).collect()))
}
