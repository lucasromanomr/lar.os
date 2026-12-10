//! Domain setup for Let's Encrypt.

use axum::Json;
use axum::extract::State;
use lar_application::certificates::AcmeOverview;
use lar_domain::certificates::{AcmeSettings, ChallengeMethod};
use lar_domain::gateway::Hostname;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::CertificatesState;
use crate::error::ApiError;

/// How Let's Encrypt checks domain ownership.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChallengeMethodDto {
    /// A file on port 80 (router must forward 80 and 443).
    Http01,
    /// A TXT record through the Cloudflare API (no open port, wildcard included).
    Dns01,
}

/// The domain setup. `domain` is absent until the owner sets one.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AcmeOverviewDto {
    pub domain: Option<String>,
    pub email: Option<String>,
    pub staging: bool,
    pub method: ChallengeMethodDto,
    /// Whether a Cloudflare API token is stored. The token is never sent back.
    pub cloudflare_token_saved: bool,
}

/// Body of `PUT /acme`. An empty `email` means none.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AcmeSettingsRequest {
    pub domain: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub staging: bool,
    pub method: ChallengeMethodDto,
}

/// `GET /api/v1/certificates/acme`.
pub async fn get(State(state): State<CertificatesState>) -> Result<Json<AcmeOverviewDto>, ApiError> {
    Ok(Json(overview(state.acme_settings.execute().await?)))
}

/// `PUT /api/v1/certificates/acme`: save the domain setup (does not issue yet).
pub async fn put(
    State(state): State<CertificatesState>,
    Json(req): Json<AcmeSettingsRequest>,
) -> Result<Json<AcmeOverviewDto>, ApiError> {
    let method = match req.method {
        ChallengeMethodDto::Http01 => ChallengeMethod::Http01,
        ChallengeMethodDto::Dns01 => ChallengeMethod::Dns01,
    };
    let settings = AcmeSettings::new(Hostname::parse(&req.domain)?, &req.email, req.staging, method)?;
    state.configure_acme.execute(settings).await?;
    Ok(Json(overview(state.acme_settings.execute().await?)))
}

fn overview(o: AcmeOverview) -> AcmeOverviewDto {
    let s = o.settings;
    AcmeOverviewDto {
        domain: s.as_ref().map(|s| s.domain.to_string()),
        email: s.as_ref().and_then(|s| s.email.clone()),
        staging: s.as_ref().is_some_and(|s| s.staging),
        method: match s.map(|s| s.method) {
            Some(ChallengeMethod::Http01) => ChallengeMethodDto::Http01,
            Some(ChallengeMethod::Dns01) | None => ChallengeMethodDto::Dns01,
        },
        cloudflare_token_saved: o.cloudflare_token_saved,
    }
}
