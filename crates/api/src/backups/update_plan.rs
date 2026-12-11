use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::backups::PlanId;

use super::{BackupsState, PlanSettingsDto};
use crate::error::ApiError;

/// `PUT /api/v1/backups/plans/{id}`: `204`; the folder and password never change.
pub async fn handle(
    State(state): State<BackupsState>,
    Path(id): Path<i64>,
    Json(dto): Json<PlanSettingsDto>,
) -> Result<StatusCode, ApiError> {
    state.update.execute(PlanId(id), dto.parse()?).await?;
    Ok(StatusCode::NO_CONTENT)
}
