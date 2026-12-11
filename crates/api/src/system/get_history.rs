use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use lar_domain::system::{HistoryPoint, HistoryRange};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::SystemState;
use crate::error::ApiError;

/// Query of `GET /api/v1/system/history`: `range` is `hour` (default), `day` or `week`.
#[derive(Debug, Deserialize)]
pub struct HistoryQuery {
    range: Option<String>,
}

/// One averaged bucket of usage.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryPointDto {
    /// Start of the bucket, in Unix seconds.
    #[ts(type = "number")]
    pub at: i64,
    pub cpu_percent: f32,
    pub memory_percent: f32,
    pub temperature_celsius: Option<f32>,
    #[ts(type = "number")]
    pub rx_bytes_per_sec: u64,
    #[ts(type = "number")]
    pub tx_bytes_per_sec: u64,
    pub lar_cpu_percent: f32,
    #[ts(type = "number")]
    pub lar_memory_bytes: u64,
}

impl From<HistoryPoint> for HistoryPointDto {
    fn from(p: HistoryPoint) -> Self {
        Self {
            at: p.at,
            cpu_percent: p.cpu_percent,
            memory_percent: p.memory_percent,
            temperature_celsius: p.temperature_celsius,
            rx_bytes_per_sec: p.rx_bytes_per_sec,
            tx_bytes_per_sec: p.tx_bytes_per_sec,
            lar_cpu_percent: p.lar_cpu_percent,
            lar_memory_bytes: p.lar_memory_bytes,
        }
    }
}

/// Body of `GET /api/v1/system/history`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryDto {
    pub range: String,
    /// Length of one bucket in seconds (60, 300 or 3600).
    #[ts(type = "number")]
    pub bucket_seconds: i64,
    /// Oldest first; buckets with no reading (server off) are missing.
    pub points: Vec<HistoryPointDto>,
}

pub async fn handle(
    State(state): State<SystemState>,
    q: Result<Query<HistoryQuery>, QueryRejection>,
) -> Result<Json<HistoryDto>, ApiError> {
    let Query(q) = q?;
    let range = HistoryRange::parse(q.range.as_deref().unwrap_or("hour"))?;
    let points = state.get_history.execute(range).await?;
    Ok(Json(HistoryDto {
        range: range.as_str().to_owned(),
        bucket_seconds: range.bucket_seconds(),
        points: points.into_iter().map(Into::into).collect(),
    }))
}
