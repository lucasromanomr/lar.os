use axum::Json;
use axum::extract::{Path, State};
use lar_domain::files::UploadId;

use super::UploadSessionDto;
use crate::error::ApiError;
use crate::files::FilesState;

/// `GET /api/v1/files/uploads/{id}`: how many bytes arrived, to resume after a dropped connection.
pub async fn handle(
    State(state): State<FilesState>,
    Path(id): Path<String>,
) -> Result<Json<UploadSessionDto>, ApiError> {
    let id = UploadId::parse(&id)?;
    Ok(Json(state.upload_status.execute(&id).await?.into()))
}
