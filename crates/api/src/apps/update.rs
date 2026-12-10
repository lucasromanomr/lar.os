use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::{AppStatusDto, AppsState};
use crate::error::ApiError;

/// `POST /api/v1/apps/{id}/update`: pulls newer images and recreates the
/// containers in the background; answers 202 like an install.
pub async fn handle(
    State(state): State<AppsState>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<AppStatusDto>), ApiError> {
    let record = state.update.execute(&id).await?;
    Ok((StatusCode::ACCEPTED, Json(record.into())))
}
