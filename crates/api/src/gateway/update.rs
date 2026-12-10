use axum::Json;
use axum::extract::{Path, State};
use lar_domain::gateway::{RouteChange, Upstream};
use serde::Deserialize;
use ts_rs::TS;

use super::{GatewayState, RouteDto};
use crate::error::ApiError;

/// Body of `PATCH /api/v1/gateway/routes/{id}`; missing fields stay as they are.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateRouteRequest {
    #[ts(optional)]
    pub target: Option<String>,
    #[ts(optional)]
    pub gate: Option<bool>,
    #[ts(optional)]
    pub enabled: Option<bool>,
}

pub async fn handle(
    State(state): State<GatewayState>,
    Path(id): Path<i64>,
    Json(req): Json<UpdateRouteRequest>,
) -> Result<Json<RouteDto>, ApiError> {
    let change = RouteChange {
        target: req.target.as_deref().map(Upstream::parse).transpose()?,
        gate: req.gate,
        enabled: req.enabled,
    };
    Ok(Json(state.update.execute(id, change).await?.into()))
}
