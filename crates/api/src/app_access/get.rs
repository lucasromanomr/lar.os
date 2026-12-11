use axum::Json;
use axum::extract::{Path, State};

use super::{AppAccessDto, AppAccessState};
use crate::error::ApiError;

/// `GET /api/v1/app-access/users/{id}`: the apps granted to that account.
pub async fn handle(
    State(state): State<AppAccessState>,
    Path(id): Path<i64>,
) -> Result<Json<AppAccessDto>, ApiError> {
    Ok(Json(state.get.granted(id).await?.into()))
}
