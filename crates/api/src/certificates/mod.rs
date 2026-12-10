//! HTTP side of the certificates feature, under `/api/v1/certificates`.

mod acme;
mod cloudflare_token;
mod disable_local;
mod download_local_ca;
mod enable_local;
mod http_challenge;
mod issue_acme;
mod list;

use std::time::{SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::routing::{get, post, put};
use lar_application::certificates::{
    AnswerHttpChallenge, ConfigureAcme, DisableLocalHttps, EnableLocalHttps, GetAcmeSettings, GetLocalCa,
    IssueAcmeCertificate, ListCertificates, SetCloudflareToken,
};
use lar_domain::certificates::{Certificate, CertificateSource, CertificateStatus};
use serde::Serialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

/// Use cases of the certificates feature.
#[derive(Debug, Clone)]
pub struct CertificatesState {
    pub list: ListCertificates,
    pub enable_local: EnableLocalHttps,
    pub disable_local: DisableLocalHttps,
    pub local_ca: GetLocalCa,
    pub acme_settings: GetAcmeSettings,
    pub configure_acme: ConfigureAcme,
    pub issue_acme: IssueAcmeCertificate,
    pub set_cloudflare_token: SetCloudflareToken,
    /// Served outside the session check, see [`challenge_routes`].
    pub answer_challenge: AnswerHttpChallenge,
}

/// Routes under `/api/v1/certificates`.
pub fn routes(state: CertificatesState) -> Router {
    Router::new()
        .route("/", get(list::handle))
        .route("/local", post(enable_local::handle).delete(disable_local::handle))
        .route("/local-ca.crt", get(download_local_ca::der))
        .route("/local-ca.mobileconfig", get(download_local_ca::apple_profile))
        .route("/acme", get(acme::get).put(acme::put))
        .route("/acme/issue", post(issue_acme::handle))
        .route("/dns/cloudflare", put(cloudflare_token::handle))
        .with_state(state)
}

/// Public route for Let's Encrypt's HTTP-01 check, mounted at the root.
pub fn challenge_routes(answer: AnswerHttpChallenge) -> Router {
    Router::new()
        .route("/.well-known/acme-challenge/{token}", get(http_challenge::handle))
        .with_state(answer)
}

/// A certificate as the web UI sees it. Keys never leave the server.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CertificateDto {
    pub id: String,
    pub source: CertificateSourceDto,
    pub names: Vec<String>,
    /// RFC 3339, UTC.
    pub not_after: String,
    pub status: CertificateStatusDto,
    pub last_error: Option<String>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CertificateSourceDto {
    Local,
    Acme,
    Tailscale,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CertificateStatusDto {
    Active,
    Pending,
    Failed,
}

impl From<Certificate> for CertificateDto {
    fn from(c: Certificate) -> Self {
        Self {
            id: c.id.to_string(),
            source: match c.source {
                CertificateSource::Local => CertificateSourceDto::Local,
                CertificateSource::Acme => CertificateSourceDto::Acme,
                CertificateSource::Tailscale => CertificateSourceDto::Tailscale,
            },
            names: c.names,
            not_after: rfc3339(c.not_after),
            status: match c.status {
                CertificateStatus::Active => CertificateStatusDto::Active,
                CertificateStatus::Pending => CertificateStatusDto::Pending,
                CertificateStatus::Failed => CertificateStatusDto::Failed,
            },
            last_error: c.last_error,
        }
    }
}

fn rfc3339(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    OffsetDateTime::from_unix_timestamp(i64::try_from(secs).unwrap_or(i64::MAX))
        .ok()
        .and_then(|t| t.format(&Rfc3339).ok())
        .unwrap_or_default()
}
