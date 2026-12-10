use std::collections::BTreeMap;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::apps::AppId;
use serde::Deserialize;
use ts_rs::TS;

use super::AppJobsState;
use super::dto::JobTicketDto;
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
}

/// `POST /api/v1/apps/install`: starts installing a store app.
pub async fn handle(
    State(state): State<AppJobsState>,
    Json(req): Json<InstallRequest>,
) -> Result<(StatusCode, Json<JobTicketDto>), ApiError> {
    let id = AppId::parse(&req.store_id)?;
    let ticket = state.install.execute(&id, &req.ports.unwrap_or_default()).await?;
    Ok(JobTicketDto::accepted(ticket))
}
