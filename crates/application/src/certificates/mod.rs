//! Use cases of the certificates feature. See `docs/features/certificates.md`.

mod activate_stored;
mod answer_http_challenge;
mod configure_acme;
mod disable_local_https;
mod enable_local_https;
mod get_acme_settings;
mod get_local_ca;
mod http01_tokens;
mod issue_acme_certificate;
mod list_certificates;
mod local_issuer;
mod renew_acme_certificate;
mod renew_local_certificate;
mod responder;
mod set_cloudflare_token;

#[cfg(test)]
mod fake;

pub use activate_stored::ActivateStoredCertificates;
pub use answer_http_challenge::AnswerHttpChallenge;
pub use configure_acme::ConfigureAcme;
pub use disable_local_https::DisableLocalHttps;
pub use enable_local_https::EnableLocalHttps;
pub use get_acme_settings::{AcmeOverview, GetAcmeSettings};
pub use get_local_ca::{GetLocalCa, LocalCaDownload};
pub use http01_tokens::Http01Tokens;
pub use issue_acme_certificate::{IssueAcmeCertificate, IssueTicket};
pub use list_certificates::ListCertificates;
pub use local_issuer::LocalIssuer;
pub use renew_acme_certificate::RenewAcmeCertificate;
pub use renew_local_certificate::RenewLocalCertificate;
pub use set_cloudflare_token::SetCloudflareToken;
