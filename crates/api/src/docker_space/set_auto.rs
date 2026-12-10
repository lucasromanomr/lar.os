use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use serde::Deserialize;
use ts_rs::TS;

use super::{AutoCleanDto, DockerSpaceState};
use crate::error::ApiError;

/// Body of `PUT /api/v1/docker/space/auto`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct AutoCleanInputDto {
    pub enabled: bool,
}

/// `PUT /api/v1/docker/space/auto`: switches the weekly cleanup; answers the new state.
pub async fn handle(
    State(state): State<DockerSpaceState>,
    body: Result<Json<AutoCleanInputDto>, JsonRejection>,
) -> Result<Json<AutoCleanDto>, ApiError> {
    let Json(input) = body?;
    Ok(Json(state.set_auto.execute(input.enabled).await?.into()))
}
