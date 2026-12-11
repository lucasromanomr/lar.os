use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use lar_domain::ssh::SshSettings;
use serde::Deserialize;
use ts_rs::TS;

use super::{SshAccessDto, SshState};
use crate::error::ApiError;

/// Body of `PUT /api/v1/ssh`: the whole wanted state.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct SshSettingsDto {
    pub enabled: bool,
    pub tailnet_only: bool,
}

/// `PUT /api/v1/ssh`: applies the switches and answers the new state.
/// 409 `ssh_tailnet_not_connected` when the restriction would lock everyone out.
pub async fn handle(
    State(state): State<SshState>,
    body: Result<Json<SshSettingsDto>, JsonRejection>,
) -> Result<Json<SshAccessDto>, ApiError> {
    let Json(input) = body?;
    let wanted = SshSettings {
        enabled: input.enabled,
        tailnet_only: input.tailnet_only,
    };
    Ok(Json(state.update.execute(wanted).await?.into()))
}
