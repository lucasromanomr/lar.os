//! `POST /api/v1/ddns/update`.

use axum::Json;
use axum::extract::State;

use super::{DdnsDto, DdnsState};
use crate::error::ApiError;
use lar_domain::DomainError;

/// Sends the address now, even when the provider has it, and answers with the result.
pub async fn post(State(state): State<DdnsState>) -> Result<Json<DdnsDto>, ApiError> {
    state.sync.execute(true).await?;
    let overview = state
        .get
        .execute()
        .await?
        .ok_or(DomainError::NotFound("dynamic DNS".into()))?;
    Ok(Json(overview.into()))
}
