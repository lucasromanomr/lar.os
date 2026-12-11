use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use lar_domain::auth::User;
use serde::Deserialize;
use ts_rs::TS;

use super::UsersState;
use crate::error::ApiError;

/// Body of `POST /api/v1/users/{id}/password`.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResetPasswordDto {
    pub password: String,
}

impl std::fmt::Debug for ResetPasswordDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ResetPasswordDto { *** }")
    }
}

/// `POST /api/v1/users/{id}/password`: `204`; that person's sessions end.
pub async fn handle(
    State(state): State<UsersState>,
    Extension(actor): Extension<User>,
    Path(id): Path<i64>,
    Json(body): Json<ResetPasswordDto>,
) -> Result<StatusCode, ApiError> {
    state.reset_password.execute(&actor, id, &body.password).await?;
    Ok(StatusCode::NO_CONTENT)
}
