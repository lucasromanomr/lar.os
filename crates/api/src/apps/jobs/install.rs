use std::collections::BTreeMap;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::apps::AppId;
use serde::Deserialize;
use ts_rs::TS;

use super::AppJobsState;
use super::dto::JobTicketDto;
use super::permissions_dto::PermissionsDto;
use crate::error::ApiError;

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
}

/// `POST /api/v1/apps/install`: starts installing a store app.
pub async fn handle(
    State(state): State<AppJobsState>,
    Json(req): Json<InstallRequest>,
) -> Result<(StatusCode, Json<JobTicketDto>), ApiError> {
    let id = AppId::parse(&req.store_id)?;
    let approved = req.approved.map(Into::into);
    let ports = req.ports.unwrap_or_default();
    let ticket = state.install.execute(&id, &ports, approved.as_ref()).await?;
    Ok(JobTicketDto::accepted(ticket))
}
