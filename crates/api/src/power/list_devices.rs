use axum::Json;
use axum::extract::State;

use super::{PowerState, WolDeviceDto};
use crate::error::ApiError;

/// `GET /api/v1/power/wol/devices`, oldest first.
pub async fn handle(State(state): State<PowerState>) -> Result<Json<Vec<WolDeviceDto>>, ApiError> {
    let devices = state.list_devices.execute().await?;
    Ok(Json(devices.into_iter().map(Into::into).collect()))
}
