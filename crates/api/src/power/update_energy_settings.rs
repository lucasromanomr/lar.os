use axum::Json;
use axum::extract::State;
use lar_domain::DomainError;
use lar_domain::power::{CurrencyCode, EnergySettings};

use super::{EnergySettingsDto, PowerState};
use crate::error::ApiError;

/// `PUT /api/v1/power/energy/settings`: replaces every value, answering with them.
pub async fn handle(
    State(state): State<PowerState>,
    Json(dto): Json<EnergySettingsDto>,
) -> Result<Json<EnergySettingsDto>, ApiError> {
    let settings = EnergySettings::new(
        dto.tariff_per_kwh,
        CurrencyCode::parse(&dto.currency)?,
        dto.estimate_idle_watts,
        dto.estimate_max_watts,
    )?;
    let update = state.update_energy_settings;
    let saved = tokio::spawn(async move { update.execute(settings).await })
        .await
        .map_err(|e| DomainError::external("energy settings update", e))??;
    Ok(Json(saved.into()))
}
