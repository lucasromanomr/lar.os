use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use super::{LinkDto, LinkInputDto, LinksState};
use crate::error::ApiError;

/// `POST /api/v1/links`: `201` with the saved link, `409` once the list is full.
pub async fn handle(
    State(state): State<LinksState>,
    Json(dto): Json<LinkInputDto>,
) -> Result<(StatusCode, Json<LinkDto>), ApiError> {
    let saved = state.add.execute(dto.try_into()?).await?;
    Ok((StatusCode::CREATED, Json(saved.into())))
}
