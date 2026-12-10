use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::gateway::{Hostname, NewRoute, Upstream};
use serde::Deserialize;
use ts_rs::TS;

use super::{GatewayState, RouteDto};
use crate::error::ApiError;

/// Body of `POST /api/v1/gateway/routes`. `gate` defaults to on.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreateRouteRequest {
    pub hostname: String,
    pub target: String,
    #[ts(optional)]
    pub gate: Option<bool>,
    #[ts(optional)]
    pub app_id: Option<String>,
}

pub async fn handle(
    State(state): State<GatewayState>,
    Json(req): Json<CreateRouteRequest>,
) -> Result<(StatusCode, Json<RouteDto>), ApiError> {
    let route = NewRoute {
        hostname: Hostname::parse(&req.hostname)?,
        target: Upstream::parse(&req.target)?,
        gate: req.gate.unwrap_or(true),
        app_id: req.app_id,
    };
    let created = state.create.execute(route).await?;
    Ok((StatusCode::CREATED, Json(created.into())))
}
