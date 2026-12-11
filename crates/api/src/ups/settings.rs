//! `PUT /api/v1/ups/settings`.

use axum::Json;
use axum::extract::State;

use super::{UpsSettingsDto, UpsState};
use crate::error::ApiError;

/// Saves what happens when the power fails.
pub async fn handle(
    State(state): State<UpsState>,
    Json(body): Json<UpsSettingsDto>,
) -> Result<Json<UpsSettingsDto>, ApiError> {
    Ok(Json(
        state
            .update
            .execute(body.shutdown, body.shutdown_at)
            .await?
            .into(),
    ))
}
