use axum::Json;
use axum::extract::State;

use super::{DesktopLayoutDto, DesktopState};
use crate::error::ApiError;

/// `PUT /api/v1/desktop/layout`: replaces the layout and returns it.
pub async fn handle(
    State(state): State<DesktopState>,
    Json(body): Json<DesktopLayoutDto>,
) -> Result<Json<DesktopLayoutDto>, ApiError> {
    let layout = body.try_into()?;
    Ok(Json(state.save.execute(layout).await?.into()))
}
