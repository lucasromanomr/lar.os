//! `GET /api/v1/ddns`.

use axum::Json;
use axum::extract::State;

use super::{DdnsDto, DdnsState};
use crate::error::ApiError;

/// The setting, or `null` while none is saved.
pub async fn get(State(state): State<DdnsState>) -> Result<Json<Option<DdnsDto>>, ApiError> {
    Ok(Json(state.get.execute().await?.map(Into::into)))
}
