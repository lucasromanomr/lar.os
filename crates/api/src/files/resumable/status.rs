use axum::Json;
use axum::extract::Path;
use lar_domain::files::UploadId;

use super::UploadSessionDto;
use crate::error::ApiError;
use crate::files::Files;

/// `GET /api/v1/files/uploads/{id}`: how many bytes arrived, to resume after a dropped connection.
pub async fn handle(Files(state): Files, Path(id): Path<String>) -> Result<Json<UploadSessionDto>, ApiError> {
    let id = UploadId::parse(&id)?;
    Ok(Json(state.upload_status.execute(&id).await?.into()))
}
