use axum::Json;
use axum::extract::State;
use serde::Serialize;
use ts_rs::TS;

use super::{StoreState, rfc3339};
use crate::error::ApiError;

/// Body of `POST /api/v1/store/refresh`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RefreshDto {
    pub app_count: usize,
    /// RFC 3339 UTC.
    pub refreshed_at: Option<String>,
}

/// Downloads the catalog again. On failure the old catalog stays and the answer is 500.
pub async fn handle(State(state): State<StoreState>) -> Result<Json<RefreshDto>, ApiError> {
    let catalog = state.refresh.execute().await?;
    Ok(Json(RefreshDto {
        app_count: catalog.apps.len(),
        refreshed_at: rfc3339(catalog.refreshed_at),
    }))
}
