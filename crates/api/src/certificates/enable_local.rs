use axum::Json;
use axum::extract::State;

use super::{CertificateDto, CertificatesState};
use crate::error::ApiError;

/// `POST /api/v1/certificates/local`: turn on HTTPS for the home network.
pub async fn handle(State(state): State<CertificatesState>) -> Result<Json<CertificateDto>, ApiError> {
    Ok(Json(state.enable_local.execute().await?.into()))
}
