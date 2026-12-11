use axum::Json;
use axum::extract::State;
use lar_application::apps::AppUsageEntry;
use serde::Serialize;
use ts_rs::TS;

use super::AppsState;
use super::stats::AppUsageDto;
use crate::error::ApiError;

/// One installed app in `GET /api/v1/apps/usage`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppUsageEntryDto {
    pub id: String,
    pub usage: AppUsageDto,
}

impl From<AppUsageEntry> for AppUsageEntryDto {
    fn from(e: AppUsageEntry) -> Self {
        Self {
            id: e.id.as_str().to_owned(),
            usage: e.usage.into(),
        }
    }
}

/// `GET /api/v1/apps/usage`: CPU, memory and network totals of every installed
/// app (takes about a second, like one app's stats).
pub async fn handle(State(state): State<AppsState>) -> Result<Json<Vec<AppUsageEntryDto>>, ApiError> {
    let entries = state.usage.execute().await?;
    Ok(Json(entries.into_iter().map(Into::into).collect()))
}
