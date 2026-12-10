use axum::Json;
use axum::extract::{Path, State};

use super::{LinkDto, LinkInputDto, LinksState};
use crate::error::ApiError;

/// `PUT /api/v1/links/{id}`: new title and address, `404` for an unknown link.
pub async fn handle(
    State(state): State<LinksState>,
    Path(id): Path<i64>,
    Json(dto): Json<LinkInputDto>,
) -> Result<Json<LinkDto>, ApiError> {
    let saved = state.update.execute(id, dto.try_into()?).await?;
    Ok(Json(saved.into()))
}
