use axum::Json;
use axum::extract::State;
use serde::Serialize;
use ts_rs::TS;

use super::TwoFactorState;
use crate::error::ApiError;

/// Answer of `GET /api/v1/two-factor/users`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TwoFactorUsersDto {
    #[ts(type = "Array<number>")]
    pub user_ids: Vec<i64>,
}

/// `GET /api/v1/two-factor/users`: ids of the users whose sign-in asks for a code.
pub async fn handle(State(state): State<TwoFactorState>) -> Result<Json<TwoFactorUsersDto>, ApiError> {
    let user_ids = state.list_users.execute().await?;
    Ok(Json(TwoFactorUsersDto { user_ids }))
}
