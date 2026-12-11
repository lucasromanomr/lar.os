use axum::Json;
use axum::extract::{Path, State};

use super::{AppAccessDto, AppAccessState};
use crate::error::ApiError;

/// `PUT /api/v1/app-access/users/{id}`: replaces the apps granted to that account and
/// answers with what was kept.
pub async fn handle(
    State(state): State<AppAccessState>,
    Path(id): Path<i64>,
    Json(body): Json<AppAccessDto>,
) -> Result<Json<AppAccessDto>, ApiError> {
    Ok(Json(state.set.execute(id, &body.apps).await?.into()))
}
