mod cloudflare_dns;
mod instant_acme_client;
mod rcgen_authority;
mod rustls_certificates;
mod sqlite_acme_settings;
mod sqlite_certificate_store;
mod system_network_identity;

pub use cloudflare_dns::CloudflareDns;
pub use instant_acme_client::InstantAcmeClient;
pub use rcgen_authority::RcgenAuthority;
pub use rustls_certificates::RustlsCertificates;
pub use sqlite_acme_settings::SqliteAcmeSettings;
pub use sqlite_certificate_store::SqliteCertificateStore;
pub use system_network_identity::SystemNetworkIdentity;

/// Installs the process-wide rustls crypto provider used by outbound HTTPS
/// clients (ACME, Cloudflare). Safe to call more than once.
// ring is deprecated in rustls for lacking post-quantum key exchange; it is
// kept on purpose because it cross-compiles to the Pi without a C toolchain
// (see docs/adr/0004-built-in-gateway.md).
#[allow(deprecated)]
pub(crate) fn install_crypto_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// End of validity of the first (leaf) certificate in a PEM chain.
pub(crate) fn leaf_not_after(chain_pem: &str) -> Result<std::time::SystemTime, lar_domain::DomainError> {
    let (_, pem) = x509_parser::pem::parse_x509_pem(chain_pem.as_bytes())
        .map_err(|e| lar_domain::DomainError::external("certificate pem", e))?;
    let cert = pem
        .parse_x509()
        .map_err(|e| lar_domain::DomainError::external("certificate", e))?;
    let secs = u64::try_from(cert.validity().not_after.timestamp())
        .map_err(|_| lar_domain::DomainError::Invalid("certificate ends before 1970".into()))?;
    Ok(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(secs))
}
