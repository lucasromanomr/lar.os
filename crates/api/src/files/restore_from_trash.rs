use axum::Json;
use axum::extract::{Path, State};

use super::{EntryDto, FilesState};
use crate::error::ApiError;

/// `POST /api/v1/files/trash/{id}/restore`: back to where it was.
pub async fn handle(
    State(state): State<FilesState>,
    Path(id): Path<i64>,
) -> Result<Json<EntryDto>, ApiError> {
    Ok(Json(state.restore.execute(id).await?.into()))
}
