//! `PUT /api/v1/ddns`.

use axum::Json;
use axum::extract::State;
use lar_application::ddns::DdnsInput;

use super::{DdnsDto, DdnsState, SaveDdnsDto};
use crate::error::ApiError;

/// Saves the setting and updates the name at once; the answer carries how that went.
pub async fn put(
    State(state): State<DdnsState>,
    Json(body): Json<SaveDdnsDto>,
) -> Result<Json<DdnsDto>, ApiError> {
    let input = DdnsInput {
        provider: body.provider,
        hostname: body.hostname,
        secret: body.secret,
        enabled: body.enabled,
    };
    Ok(Json(state.save.execute(input).await?.into()))
}
