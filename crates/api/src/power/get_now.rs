use axum::Json;
use axum::extract::State;
use serde::Serialize;
use ts_rs::TS;

use super::{PowerSourceDto, PowerState, rfc3339};
use crate::error::ApiError;

/// The newest power reading.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PowerNowDto {
    pub watts: f64,
    #[ts(as = "PowerSourceDto")]
    pub source: String,
    /// Whether USB devices, disks and power supply losses are included (never, today).
    pub includes_peripherals: bool,
    /// RFC 3339, UTC.
    pub measured_at: String,
}

/// `GET /api/v1/power/now`; `503` until the first sample.
pub async fn handle(State(state): State<PowerState>) -> Result<Json<PowerNowDto>, ApiError> {
    let r = state.now.execute().await?;
    Ok(Json(PowerNowDto {
        watts: (r.watts * 100.0).round() / 100.0,
        source: r.source.as_str().to_owned(),
        includes_peripherals: r.source.includes_peripherals(),
        measured_at: rfc3339(r.at),
    }))
}
