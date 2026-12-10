use axum::Json;
use axum::extract::State;

use super::{CertificateDto, CertificatesState};
use crate::error::ApiError;

/// `GET /api/v1/certificates`.
pub async fn handle(State(state): State<CertificatesState>) -> Result<Json<Vec<CertificateDto>>, ApiError> {
    let certs = state.list.execute().await?;
    Ok(Json(certs.into_iter().map(CertificateDto::from).collect()))
}
