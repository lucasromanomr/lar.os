use axum::Json;
use axum::extract::State;

use super::{AutomationDto, AutomationsState};
use crate::error::ApiError;

/// `GET /api/v1/automations`.
pub async fn handle(State(state): State<AutomationsState>) -> Result<Json<Vec<AutomationDto>>, ApiError> {
    let all = state.list.execute().await?;
    Ok(Json(all.into_iter().map(Into::into).collect()))
}
