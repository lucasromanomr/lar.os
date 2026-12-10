//! `GET /api/v1/apps/updates`: what the last daily check found.

use axum::Json;
use axum::extract::State;
use lar_application::apps::AppUpdate;
use serde::Serialize;
use ts_rs::TS;

use super::AppJobsState;
use super::permissions_dto::PermissionsDto;
use super::versions::ServiceImageDto;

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
    /// Every service's image, with what is newer for it.
    pub services: Vec<ServiceImageDto>,
    /// What the updated app would ask for.
    pub permissions: PermissionsDto,
    /// The user must approve `permissions` before updating (send them back
    /// as `approved`); automatic updates wait for it.
    pub approval_required: bool,
}

impl From<AppUpdate> for AppUpdateDto {
    fn from(u: AppUpdate) -> Self {
        Self {
            app_id: u.app_id.to_string(),
            current_version: u.current_version,
            store_version: u.store_version,
            newer_images: u.newer_images,
            services: u.services.into_iter().map(Into::into).collect(),
            approval_required: u.consent.needed,
            permissions: u.consent.permissions.into(),
        }
    }
}

/// `GET /api/v1/apps/updates`: the result of the last daily update check.
pub async fn handle(State(state): State<AppJobsState>) -> Json<Vec<AppUpdateDto>> {
    Json(state.updates.last().into_iter().map(Into::into).collect())
}
