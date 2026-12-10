use axum::Json;
use axum::extract::State;
use lar_application::apps::AppUpdate;
use serde::Serialize;
use ts_rs::TS;

use super::AppJobsState;

/// An installed app with something newer to install.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppUpdateDto {
    pub app_id: String,
    pub current_version: Option<String>,
    /// The store's version, when it differs from the installed one.
    pub store_version: Option<String>,
    /// Images on moving tags (`latest`...) with a newer build in the registry.
    pub newer_images: Vec<String>,
}

impl From<AppUpdate> for AppUpdateDto {
    fn from(u: AppUpdate) -> Self {
        Self {
            app_id: u.app_id.to_string(),
            current_version: u.current_version,
            store_version: u.store_version,
            newer_images: u.newer_images,
        }
    }
}

/// `GET /api/v1/apps/updates`: the result of the last daily update check.
pub async fn handle(State(state): State<AppJobsState>) -> Json<Vec<AppUpdateDto>> {
    Json(state.updates.last().into_iter().map(Into::into).collect())
}
