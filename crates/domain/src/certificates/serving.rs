use super::{Certificate, CertificateId, KeyMaterial};
use crate::DomainError;

/// Port: the certificates the HTTPS listener presents right now. Changes apply to
/// the next handshake; open connections are not touched.
pub trait ServingCertificates: Send + Sync {
    /// `Invalid` when the material does not parse.
    fn install(&self, cert: &Certificate, material: &KeyMaterial) -> Result<(), DomainError>;
    fn remove(&self, id: &CertificateId);
}
