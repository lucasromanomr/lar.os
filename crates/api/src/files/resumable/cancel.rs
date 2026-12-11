use axum::extract::Path;
use axum::http::StatusCode;
use lar_domain::files::UploadId;

use crate::error::ApiError;
use crate::files::Files;

/// `DELETE /api/v1/files/uploads/{id}`: gives up and frees the space; 204 even when already gone.
pub async fn handle(Files(state): Files, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    let id = UploadId::parse(&id)?;
    state.cancel_upload.execute(&id).await?;
    Ok(StatusCode::NO_CONTENT)
}
