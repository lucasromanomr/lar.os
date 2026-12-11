use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::store::SourceId;
use serde::Deserialize;
use ts_rs::TS;

use super::StoreState;
use crate::error::ApiError;

/// Body of `PATCH /api/v1/store/sources/{id}`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateStoreSourceRequest {
    pub enabled: bool,
}

/// `PATCH /api/v1/store/sources/{id}`: turns a source on or off (204).
pub async fn handle(
    State(state): State<StoreState>,
    Path(id): Path<String>,
    Json(req): Json<UpdateStoreSourceRequest>,
) -> Result<StatusCode, ApiError> {
    let id = SourceId::parse(&id)?;
    state.set_source_enabled.execute(&id, req.enabled).await?;
    Ok(StatusCode::NO_CONTENT)
}
