use std::fmt;
use std::net::IpAddr;
use std::time::SystemTime;

use super::KeyMaterial;
use crate::DomainError;

/// The certificate authority LarOS creates for the home network.
#[derive(Clone, PartialEq, Eq)]
pub struct LocalCa {
    pub cert_pem: String,
    pub key_pem: String,
    /// DER of the CA certificate, what phones and computers install.
    pub cert_der: Vec<u8>,
    /// SHA-256 of `cert_der`.
    pub fingerprint: [u8; 32],
}

impl fmt::Debug for LocalCa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalCa").finish_non_exhaustive()
    }
}

/// A server certificate to sign with the local authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerCertRequest {
    pub dns_names: Vec<String>,
    pub ips: Vec<IpAddr>,
    pub not_before: SystemTime,
    pub not_after: SystemTime,
}

/// Port: makes keys and signs certificates.
pub trait CertificateAuthority: Send + Sync {
    /// New authority valid for 10 years from `now`, allowed to sign only
    /// `hostname`, `*.local`, `*.home.arpa`, `localhost` and private IPs.
    fn create(&self, hostname: &str, now: SystemTime) -> Result<LocalCa, DomainError>;
    fn issue(&self, ca: &LocalCa, request: &ServerCertRequest) -> Result<KeyMaterial, DomainError>;
}
