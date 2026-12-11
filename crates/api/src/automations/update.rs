use axum::Json;
use axum::extract::{Path, State};
use lar_domain::automations::{AutomationName, AutomationPatch};
use serde::Deserialize;
use ts_rs::TS;

use super::{AutomationDto, AutomationsState};
use crate::error::ApiError;

/// Body of `PATCH /api/v1/automations/{id}`: only the fields sent change.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AutomationPatchDto {
    #[ts(optional)]
    pub name: Option<String>,
    #[ts(optional)]
    pub enabled: Option<bool>,
}

/// `PATCH /api/v1/automations/{id}`.
pub async fn handle(
    State(state): State<AutomationsState>,
    Path(id): Path<i64>,
    Json(dto): Json<AutomationPatchDto>,
) -> Result<Json<AutomationDto>, ApiError> {
    let patch = AutomationPatch {
        name: dto.name.as_deref().map(AutomationName::new).transpose()?,
        enabled: dto.enabled,
    };
    Ok(Json(state.update.execute(id, patch).await?.into()))
}
