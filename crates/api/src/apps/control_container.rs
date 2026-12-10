use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::apps::ContainerAction;

use super::AppsState;
use crate::error::ApiError;

/// `POST /api/v1/apps/containers/{id}/{start|stop|restart}`.
pub async fn handle(
    State(state): State<AppsState>,
    Path((id, action)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let action: ContainerAction = action.parse()?;
    state.control_container.execute(&id, action).await?;
    Ok(StatusCode::NO_CONTENT)
}
