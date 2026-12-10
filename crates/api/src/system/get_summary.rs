use axum::Json;
use axum::extract::State;
use lar_domain::system::SystemSummary;
use serde::Serialize;
use ts_rs::TS;

use crate::AppState;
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
}

impl From<SystemSummary> for SystemSummaryDto {
    fn from(s: SystemSummary) -> Self {
        Self {
            uptime_seconds: s.uptime.as_secs(),
            load: [s.load.one, s.load.five, s.load.fifteen],
            memory_total_bytes: s.memory.total_bytes,
            memory_used_bytes: s.memory.used_bytes(),
            hostname: s.hostname,
        }
    }
}

pub async fn handle(State(state): State<AppState>) -> Result<Json<SystemSummaryDto>, ApiError> {
    Ok(Json(state.system.get_summary.execute().await?.into()))
}
