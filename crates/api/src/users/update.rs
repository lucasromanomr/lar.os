use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use lar_domain::auth::User;
use serde::Deserialize;
use ts_rs::TS;

use super::UsersState;
use crate::auth::RoleDto;
use crate::error::ApiError;

/// Body of `PATCH /api/v1/users/{id}`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateUserDto {
    pub role: RoleDto,
}

/// `PATCH /api/v1/users/{id}`: `204` once the role changed.
pub async fn handle(
    State(state): State<UsersState>,
    Extension(actor): Extension<User>,
    Path(id): Path<i64>,
    Json(body): Json<UpdateUserDto>,
) -> Result<StatusCode, ApiError> {
    state.update_role.execute(&actor, id, body.role.into()).await?;
    Ok(StatusCode::NO_CONTENT)
}
