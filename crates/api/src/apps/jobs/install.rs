use std::collections::BTreeMap;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::apps::{AppId, AppLibrary};
use lar_domain::files::RelativePath;
use serde::Deserialize;
use ts_rs::TS;

use super::AppJobsState;
use super::dto::JobTicketDto;
use super::permissions_dto::PermissionsDto;
use super::settings_advanced_dto::EnvOverrideDto;
use crate::error::ApiError;

/// Additional access to an existing folder. Write access is an explicit opt-in.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstallLibraryDto {
    pub service: String,
    pub folder: String,
    #[serde(default)]
    pub writable: bool,
}

/// Body of `POST /api/v1/apps/install`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstallRequest {
    pub store_id: String,
    /// Port of the store file → host port to publish instead, e.g. `{ "8080": 8090 }`.
    #[serde(default)]
    #[ts(optional, type = "Record<string, number>")]
    pub ports: Option<BTreeMap<u16, u16>>,
    /// The permissions the user saw and allowed; required when the app asks
    /// for host-level power (`elevated`), refused with
    /// `app_permissions_unapproved` when it asks for more.
    #[serde(default)]
    #[ts(optional)]
    pub approved: Option<PermissionsDto>,
    /// Variables the user set in the install dialog, one entry per service;
    /// they become the app's variable settings.
    #[serde(default)]
    #[ts(optional)]
    pub env: Option<Vec<EnvOverrideDto>>,
    #[ts(optional)]
    pub library: Option<InstallLibraryDto>,
}

/// `POST /api/v1/apps/install`: starts installing a store app.
pub async fn handle(
    State(state): State<AppJobsState>,
    Json(req): Json<InstallRequest>,
) -> Result<(StatusCode, Json<JobTicketDto>), ApiError> {
    let id = AppId::parse(&req.store_id)?;
    let approved = req.approved.map(Into::into);
    let ports = req.ports.unwrap_or_default();
    let env = req.env.unwrap_or_default().into_iter().map(Into::into).collect();
    let library = match req.library {
        Some(library) => Some(AppLibrary {
            service: library.service,
            folder: RelativePath::parse(&library.folder)?,
            writable: library.writable,
        }),
        None => None,
    };
    let ticket = state
        .install
        .execute_with_library(&id, &ports, env, approved.as_ref(), library)
        .await?;
    Ok(JobTicketDto::accepted(ticket))
}
