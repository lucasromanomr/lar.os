use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::apps::ContainerAction;

use super::AppsState;
use crate::error::ApiError;

/// `POST /api/v1/apps/{id}/{start|stop|restart}`: acts on every container of the app.
pub async fn handle(
    State(state): State<AppsState>,
    Path((id, action)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let action: ContainerAction = action.parse()?;
    state.control_app.execute(&id, action).await?;
    Ok(StatusCode::NO_CONTENT)
}
