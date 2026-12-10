use axum::extract::State;
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::response::IntoResponse;

use super::CertificatesState;
use crate::error::ApiError;

/// `GET /api/v1/certificates/local-ca.crt`: DER, for Android, Windows and macOS.
pub async fn der(State(state): State<CertificatesState>) -> Result<impl IntoResponse, ApiError> {
    let download = state.local_ca.execute().await?;
    Ok((
        [
            (CONTENT_TYPE, "application/x-x509-ca-cert"),
            (CONTENT_DISPOSITION, "attachment; filename=\"lar-local-ca.crt\""),
        ],
        download.der,
    ))
}

/// `GET /api/v1/certificates/local-ca.mobileconfig`: the profile iOS installs.
pub async fn apple_profile(State(state): State<CertificatesState>) -> Result<impl IntoResponse, ApiError> {
    let download = state.local_ca.execute().await?;
    Ok((
        [
            // This type makes Safari offer to install the profile.
            (CONTENT_TYPE, "application/x-apple-aspen-config"),
            (
                CONTENT_DISPOSITION,
                "attachment; filename=\"lar-local-ca.mobileconfig\"",
            ),
        ],
        download.apple_profile,
    ))
}
