use axum::Json;
use axum::extract::State;

use super::{AppsState, ContainerDto};
use crate::error::ApiError;

/// `GET /api/v1/apps/containers`: containers Lar did not install.
pub async fn handle(State(state): State<AppsState>) -> Result<Json<Vec<ContainerDto>>, ApiError> {
    let list = state.list_containers.execute().await?;
    Ok(Json(
        list.into_iter()
            .map(|u| ContainerDto::new(u.container, u.stats))
            .collect(),
    ))
}
