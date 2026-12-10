//! Certificates for the HTTPS listener: a local authority for the home network,
//! Let's Encrypt and Tailscale. See `docs/features/certificates.md`.

mod apple_profile;
mod authority;
mod certificate;
mod certificate_store;
mod local_names;
mod network_identity;
mod serving;

pub use apple_profile::apple_profile;
pub use authority::{CertificateAuthority, LocalCa, ServerCertRequest};
pub use certificate::{
    Certificate, CertificateId, CertificateSource, CertificateStatus, KeyMaterial, RENEW_BEFORE,
    needs_renewal,
};
pub use certificate_store::CertificateStore;
pub use local_names::{LOCAL_CERT_VALIDITY, LocalNames};
pub use network_identity::NetworkIdentity;
pub use serving::ServingCertificates;
