use axum::Json;
use axum::extract::{Path, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS};
use axum::response::IntoResponse;

use super::{UserDto, UsersState};
use crate::error::ApiError;

/// `GET /api/v1/users`: every account, oldest first.
pub async fn handle(State(state): State<UsersState>) -> Result<Json<Vec<UserDto>>, ApiError> {
    let users = state.list.execute().await?;
    Ok(Json(users.into_iter().map(UserDto::from).collect()))
}

/// `GET /api/v1/users/{id}/avatar`: that account's photo, like the own one in Account.
pub async fn avatar(
    State(state): State<UsersState>,
    Path(id): Path<i64>,
) -> Result<impl IntoResponse, ApiError> {
    let avatar = state.avatar.execute(id).await?;
    Ok((
        [
            (CONTENT_TYPE, avatar.kind().mime()),
            (X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (CACHE_CONTROL, "private, max-age=31536000, immutable"),
        ],
        avatar.bytes().to_vec(),
    ))
}
