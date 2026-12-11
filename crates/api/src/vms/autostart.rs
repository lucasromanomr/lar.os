use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::Deserialize;
use ts_rs::TS;

use super::{VmsState, name};
use crate::error::ApiError;

/// Body of `PUT /api/v1/vms/{name}/autostart`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct VmAutostartDto {
    /// Start the machine when the server starts.
    pub on: bool,
}

/// `PUT /api/v1/vms/{name}/autostart`.
pub async fn handle(
    State(state): State<VmsState>,
    Path(raw): Path<String>,
    body: Result<Json<VmAutostartDto>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(input) = body?;
    state.autostart.execute(&name(&raw)?, input.on).await?;
    Ok(StatusCode::NO_CONTENT)
}
