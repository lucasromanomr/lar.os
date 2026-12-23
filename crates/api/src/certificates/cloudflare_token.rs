//! Saves the Cloudflare API token used for DNS-01.

use axum::Json;
use axum::extract::{State, rejection::JsonRejection};
use axum::http::StatusCode;
use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use serde::Deserialize;
use ts_rs::TS;

use super::CertificatesState;
use crate::error::ApiError;

/// Body of `PUT /dns/cloudflare`: an API token allowed to edit the zone's DNS.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CloudflareTokenRequest {
    pub token: String,
}

impl std::fmt::Debug for CloudflareTokenRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudflareTokenRequest").finish_non_exhaustive()
    }
}

/// `PUT /api/v1/certificates/dns/cloudflare`: check the token with Cloudflare,
/// then store it. Answers 204; the token is never returned.
pub async fn handle(
    State(state): State<CertificatesState>,
    body: Result<Json<CloudflareTokenRequest>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(req) = body.map_err(|_| DomainError::Invalid("invalid Cloudflare token request".into()))?;
    state
        .set_cloudflare_token
        .execute(ApiToken::parse(&req.token)?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
