use axum::Json;
use axum::extract::State;
use lar_domain::files::RelativePath;
use lar_domain::shares::{ShareName, TimeMachine};
use serde::Deserialize;
use ts_rs::TS;

use super::{SharesState, TimeMachineDto, parse_users, run_detached};
use crate::error::ApiError;

/// Body of `PUT /api/v1/shares/time-machine`: the whole destination.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SetTimeMachineRequest {
    pub enabled: bool,
    pub name: String,
    pub path: String,
    /// GB; leave out or `null` for no limit.
    #[ts(optional)]
    pub quota_gb: Option<u32>,
    #[ts(optional)]
    pub users: Option<Vec<String>>,
}

/// `PUT /api/v1/shares/time-machine`, answering with the saved destination.
pub async fn handle(
    State(state): State<SharesState>,
    Json(req): Json<SetTimeMachineRequest>,
) -> Result<Json<TimeMachineDto>, ApiError> {
    let tm = TimeMachine::new(
        req.enabled,
        ShareName::parse(&req.name)?,
        RelativePath::parse(&req.path)?,
        req.quota_gb,
        parse_users(req.users.as_deref().unwrap_or_default())?,
    )?;
    let set = state.set_time_machine;
    let saved = run_detached(async move { set.execute(tm).await }).await?;
    Ok(Json(saved.into()))
}
