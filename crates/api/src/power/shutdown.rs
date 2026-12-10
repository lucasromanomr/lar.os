use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::power::PowerAction;

use super::{ConfirmDto, PowerState, start_action};
use crate::error::ApiError;

/// `POST /api/v1/power/shutdown`: `202` now, the shutdown a moment later.
pub async fn handle(
    State(state): State<PowerState>,
    Json(body): Json<ConfirmDto>,
) -> Result<StatusCode, ApiError> {
    start_action(&state, PowerAction::Shutdown, body.confirm)
}
