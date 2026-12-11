use axum::Json;
use axum::extract::Path;

use super::{EntryDto, Files};
use crate::error::ApiError;

/// `POST /api/v1/files/trash/{id}/restore`: back to where it was.
pub async fn handle(Files(state): Files, Path(id): Path<i64>) -> Result<Json<EntryDto>, ApiError> {
    Ok(Json(state.restore.execute(id).await?.into()))
}
