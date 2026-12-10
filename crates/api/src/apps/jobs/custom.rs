use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::apps::{AppId, AppSource, CustomApp};
use serde::Deserialize;
use ts_rs::TS;

use super::AppJobsState;
use super::dto::JobTicketDto;
use super::permissions_dto::PermissionsDto;
use crate::error::ApiError;

/// Body of `POST /api/v1/apps/custom`: an app from the user's own compose file.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CustomAppRequest {
    /// Lowercase letters, digits and dashes; also the Compose project name.
    pub id: String,
    pub name: String,
    #[ts(optional)]
    pub icon: Option<String>,
    #[ts(optional)]
    pub web_port: Option<u16>,
    /// Defaults to `/`.
    #[ts(optional)]
    pub web_path: Option<String>,
    /// The Compose YAML.
    pub compose: String,
    /// The permissions the user saw and allowed; required when the file asks
    /// for host-level power.
    #[serde(default)]
    #[ts(optional)]
    pub approved: Option<PermissionsDto>,
}

/// `POST /api/v1/apps/custom`: starts installing a custom app.
pub async fn handle(
    State(state): State<AppJobsState>,
    Json(req): Json<CustomAppRequest>,
) -> Result<(StatusCode, Json<JobTicketDto>), ApiError> {
    let app = CustomApp {
        id: AppId::parse(&req.id)?,
        name: req.name,
        icon: req.icon.filter(|i| !i.is_empty()),
        web_port: req.web_port,
        web_path: req.web_path.unwrap_or_else(|| "/".into()),
        compose: req.compose,
        source: AppSource::Custom,
    };
    let approved = req.approved.map(Into::into);
    let ticket = state.custom.execute(app, approved.as_ref()).await?;
    Ok(JobTicketDto::accepted(ticket))
}
