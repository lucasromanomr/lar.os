use axum::Json;
use axum::extract::State;

use super::{SharesState, TimeMachineDto};
use crate::error::ApiError;

/// `GET /api/v1/shares/time-machine`.
pub async fn handle(State(state): State<SharesState>) -> Result<Json<TimeMachineDto>, ApiError> {
    Ok(Json(state.get_time_machine.execute().await?.into()))
}
