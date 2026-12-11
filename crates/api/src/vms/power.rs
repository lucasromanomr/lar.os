use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::vms::PowerAction;
use serde::Deserialize;
use ts_rs::TS;

use super::{VmsState, name};
use crate::error::ApiError;

/// A power action, as the app names it.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VmPowerActionDto {
    Start,
    Shutdown,
    ForceOff,
    Restart,
}

/// Body of `POST /api/v1/vms/{name}/power`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct VmPowerDto {
    pub action: VmPowerActionDto,
}

impl From<VmPowerActionDto> for PowerAction {
    fn from(a: VmPowerActionDto) -> Self {
        match a {
            VmPowerActionDto::Start => Self::Start,
            VmPowerActionDto::Shutdown => Self::Shutdown,
            VmPowerActionDto::ForceOff => Self::ForceOff,
            VmPowerActionDto::Restart => Self::Restart,
        }
    }
}

/// `POST /api/v1/vms/{name}/power`: 204 once libvirt took the action. A
/// shutdown only asks the guest; the list shows when it is off.
pub async fn handle(
    State(state): State<VmsState>,
    Path(raw): Path<String>,
    body: Result<Json<VmPowerDto>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(input) = body?;
    state.power.execute(&name(&raw)?, input.action.into()).await?;
    Ok(StatusCode::NO_CONTENT)
}
