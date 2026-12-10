use axum::Json;
use axum::extract::State;

use super::{GatewayState, RouteDto};
use crate::error::ApiError;

/// `GET /api/v1/gateway/routes`.
pub async fn handle(State(state): State<GatewayState>) -> Result<Json<Vec<RouteDto>>, ApiError> {
    let routes = state.list.execute().await?;
    Ok(Json(routes.into_iter().map(RouteDto::from).collect()))
}
