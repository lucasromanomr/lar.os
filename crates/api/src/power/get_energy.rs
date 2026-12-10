use axum::Json;
use axum::extract::{Query, State};
use lar_domain::power::EnergyRange;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{PowerSourceDto, PowerState, unix_rfc3339};
use crate::error::ApiError;

/// Query of `GET /api/v1/power/energy`.
#[derive(Debug, Deserialize)]
pub struct RangeQuery {
    /// `day` (default), `week`, `month` or `year`.
    range: Option<String>,
}

/// One point of the energy chart.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EnergyPointDto {
    /// Start of the point's window, RFC 3339 UTC.
    pub start: String,
    pub kwh: f64,
}

/// Energy over a range, with its cost at the current tariff.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EnergyDto {
    #[ts(type = "\"day\" | \"week\" | \"month\" | \"year\"")]
    pub range: String,
    pub points: Vec<EnergyPointDto>,
    pub total_kwh: f64,
    /// `totalKwh × tariffPerKwh`, rounded to cents.
    pub cost: f64,
    pub currency: String,
    pub tariff_per_kwh: f64,
    #[ts(as = "PowerSourceDto")]
    pub source: String,
    pub includes_peripherals: bool,
    /// Seconds east of UTC at which days and months were cut; label points in this calendar.
    pub utc_offset: i32,
}

/// `GET /api/v1/power/energy?range=day|week|month|year`.
pub async fn handle(
    State(state): State<PowerState>,
    Query(query): Query<RangeQuery>,
) -> Result<Json<EnergyDto>, ApiError> {
    let range = EnergyRange::parse(query.range.as_deref().unwrap_or("day"))?;
    let u = state.energy.execute(range).await?;
    Ok(Json(EnergyDto {
        range: u.range.as_str().to_owned(),
        points: u
            .points
            .iter()
            .map(|p| EnergyPointDto {
                start: unix_rfc3339(p.start),
                kwh: p.kwh,
            })
            .collect(),
        total_kwh: u.total_kwh,
        cost: u.cost,
        currency: u.settings.currency().to_string(),
        tariff_per_kwh: u.settings.tariff_per_kwh(),
        source: u.source.as_str().to_owned(),
        includes_peripherals: u.source.includes_peripherals(),
        utc_offset: u.utc_offset.whole_seconds(),
    }))
}
