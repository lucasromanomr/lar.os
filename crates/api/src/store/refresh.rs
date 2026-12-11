use axum::Json;
use axum::extract::State;
use serde::Serialize;
use ts_rs::TS;

use super::{StoreState, rfc3339};
use crate::error::ApiError;

/// Answer of `POST /api/v1/store/refresh`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RefreshDto {
    /// A newer catalog was downloaded.
    pub changed: bool,
    pub app_count: u32,
    pub fetched_at: Option<String>,
    /// Sources that could not be read this time (they keep their last apps).
    pub failed: Vec<String>,
}

pub async fn handle(State(state): State<StoreState>) -> Result<Json<RefreshDto>, ApiError> {
    let out = state.refresh.execute().await?;
    Ok(Json(RefreshDto {
        changed: out.changed,
        app_count: u32::try_from(out.app_count).unwrap_or(u32::MAX),
        fetched_at: out.fetched_at.map(rfc3339),
        failed: out.failed.iter().map(ToString::to_string).collect(),
    }))
}
