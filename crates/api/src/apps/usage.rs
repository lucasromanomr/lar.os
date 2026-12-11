use axum::extract::State;
use axum::{Extension, Json};
use lar_application::apps::AppUsageEntry;
use lar_domain::auth::User;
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
/// A member only gets the apps granted to them.
pub async fn handle(
    State(state): State<AppsState>,
    user: Option<Extension<User>>,
) -> Result<Json<Vec<AppUsageEntryDto>>, ApiError> {
    let mut entries = state.usage.execute().await?;
    if let Some(Extension(user)) = user
        && let Some(granted) = state.access.execute(&user).await?
    {
        entries.retain(|e| granted.allows(e.id.as_str()));
    }
    Ok(Json(entries.into_iter().map(Into::into).collect()))
}
