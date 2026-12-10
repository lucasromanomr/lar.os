use axum::Json;
use axum::extract::State;
use lar_domain::system::SystemSummary;
use serde::Serialize;
use ts_rs::TS;

use super::SystemState;
use crate::error::ApiError;

/// Wire format of `GET /api/v1/system/summary`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SystemSummaryDto {
    pub hostname: String,
    #[ts(type = "number")]
    pub uptime_seconds: u64,
    pub load: [f64; 3],
    #[ts(type = "number")]
    pub memory_total_bytes: u64,
    #[ts(type = "number")]
    pub memory_used_bytes: u64,
    /// True in trial mode: network, power, Samba and time-zone changes answer `trial_mode`.
    pub trial: bool,
}

impl SystemSummaryDto {
    fn new(s: SystemSummary, trial: bool) -> Self {
        Self {
            trial,
            uptime_seconds: s.uptime.as_secs(),
            load: [s.load.one, s.load.five, s.load.fifteen],
            memory_total_bytes: s.memory.total_bytes,
            memory_used_bytes: s.memory.used_bytes(),
            hostname: s.hostname,
        }
    }
}

pub async fn handle(State(state): State<SystemState>) -> Result<Json<SystemSummaryDto>, ApiError> {
    let summary = state.get_summary.execute().await?;
    Ok(Json(SystemSummaryDto::new(summary, state.trial)))
}
