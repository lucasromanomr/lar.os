use axum::Json;
use axum::extract::State;

use super::{ShareLinkDto, ShareLinksState};
use crate::error::ApiError;

/// `GET /api/v1/share-links`: every link, newest first.
pub async fn handle(State(state): State<ShareLinksState>) -> Result<Json<Vec<ShareLinkDto>>, ApiError> {
    let links = state.list.execute().await?;
    Ok(Json(links.into_iter().map(Into::into).collect()))
}
