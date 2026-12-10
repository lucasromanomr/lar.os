use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::power::PowerAction;

use super::{ConfirmDto, PowerState, start_action};
use crate::error::ApiError;

/// `POST /api/v1/power/restart`: `202` now, the restart a moment later.
pub async fn handle(
    State(state): State<PowerState>,
    Json(body): Json<ConfirmDto>,
) -> Result<StatusCode, ApiError> {
    start_action(&state, PowerAction::Restart, body.confirm)
}
