use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use lar_domain::DomainError;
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

/// Refuses the name this request came through: that is the address Lar's own
/// UI answers on, and routing it to an app would hide the UI and this API.
pub async fn handle(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Json(req): Json<CreateRouteRequest>,
) -> Result<(StatusCode, Json<RouteDto>), ApiError> {
    let hostname = Hostname::parse(&req.hostname)?;
    let own = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .and_then(Hostname::from_request_host);
    if own.as_ref() == Some(&hostname) {
        return Err(
            DomainError::Invalid(format!("{hostname} is the address Lar itself is answering on")).into(),
        );
    }
    let route = NewRoute {
        hostname,
        target: Upstream::parse(&req.target)?,
        gate: req.gate.unwrap_or(true),
        app_id: req.app_id,
    };
    let created = state.create.execute(route).await?;
    Ok((StatusCode::CREATED, Json(created.into())))
}
