use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use super::{AutomationDto, AutomationsState, NewAutomationDto};
use crate::error::ApiError;

/// `POST /api/v1/automations`: creates it switched on.
pub async fn handle(
    State(state): State<AutomationsState>,
    Json(dto): Json<NewAutomationDto>,
) -> Result<(StatusCode, Json<AutomationDto>), ApiError> {
    let saved = state.add.execute(dto.into_domain()?).await?;
    Ok((StatusCode::CREATED, Json(saved.into())))
}
