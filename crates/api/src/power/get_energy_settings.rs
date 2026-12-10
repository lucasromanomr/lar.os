use axum::Json;
use axum::extract::State;

use super::{EnergySettingsDto, PowerState};
use crate::error::ApiError;

/// `GET /api/v1/power/energy/settings`.
pub async fn handle(State(state): State<PowerState>) -> Result<Json<EnergySettingsDto>, ApiError> {
    Ok(Json(state.get_energy_settings.execute().await?.into()))
}
