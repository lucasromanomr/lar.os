use axum::Json;
use axum::extract::State;

use super::{LinkDto, LinksState};
use crate::error::ApiError;

/// `GET /api/v1/links`: every link, oldest first.
pub async fn handle(State(state): State<LinksState>) -> Result<Json<Vec<LinkDto>>, ApiError> {
    let links = state.list.execute().await?;
    Ok(Json(links.into_iter().map(Into::into).collect()))
}
