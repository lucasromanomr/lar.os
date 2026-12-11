use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use ts_rs::TS;

use super::{UserDto, UsersState};
use crate::auth::RoleDto;
use crate::error::ApiError;

/// Body of `POST /api/v1/users`.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewUserDto {
    pub username: String,
    /// The first password; the person changes it in Account.
    pub password: String,
    pub role: RoleDto,
}

impl std::fmt::Debug for NewUserDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewUserDto")
            .field("username", &self.username)
            .field("role", &self.role)
            .finish_non_exhaustive()
    }
}

/// `POST /api/v1/users`: `201` with the new account.
pub async fn handle(
    State(state): State<UsersState>,
    Json(body): Json<NewUserDto>,
) -> Result<(StatusCode, Json<UserDto>), ApiError> {
    state
        .create
        .execute(&body.username, &body.password, body.role.into())
        .await?;
    // Answered as listed, so the new row looks like the others (no profile yet).
    let created = state
        .list
        .execute()
        .await?
        .into_iter()
        .find(|e| e.profile.username.as_str() == body.username.trim().to_lowercase())
        .map(UserDto::from)
        .ok_or_else(|| lar_domain::DomainError::NotFound("user".into()))?;
    Ok((StatusCode::CREATED, Json(created)))
}
