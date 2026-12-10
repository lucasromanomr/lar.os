use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::apps::{AppId, ContainerAction};

use super::AppsState;
use crate::error::ApiError;

/// `POST /api/v1/apps/{id}/{start|stop|restart}`: 204 once Docker is done.
pub async fn handle(
    State(state): State<AppsState>,
    Path((id, action)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let id = AppId::parse(&id)?;
    let action: ContainerAction = action.parse()?;
    state.control.execute(&id, action).await?;
    Ok(StatusCode::NO_CONTENT)
}
