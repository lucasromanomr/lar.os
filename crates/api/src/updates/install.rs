use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use super::{UpdateStatusDto, UpdatesState};
use crate::error::ApiError;

/// `POST /api/v1/updates/install`: 202 once the install holds its slot; the
/// download, checks and installer run in the background, past the request.
pub async fn handle(
    State(state): State<UpdatesState>,
) -> Result<(StatusCode, Json<UpdateStatusDto>), ApiError> {
    let (status, pending) = state.install.execute().await?;
    tokio::spawn(pending.run());
    Ok((StatusCode::ACCEPTED, Json(status.into())))
}
