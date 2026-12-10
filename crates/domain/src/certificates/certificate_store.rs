use async_trait::async_trait;

use super::{Certificate, CertificateId, KeyMaterial, LocalCa};
use crate::DomainError;

/// Port: certificates and keys at rest. Keys go to files only the server can read.
#[async_trait]
pub trait CertificateStore: Send + Sync {
    async fn load_ca(&self) -> Result<Option<LocalCa>, DomainError>;
    async fn save_ca(&self, ca: &LocalCa) -> Result<(), DomainError>;
    async fn delete_ca(&self) -> Result<(), DomainError>;
    async fn list(&self) -> Result<Vec<Certificate>, DomainError>;
    async fn load(&self, id: &CertificateId) -> Result<Option<(Certificate, KeyMaterial)>, DomainError>;
    /// Replaces any certificate with the same id.
    async fn save(&self, cert: &Certificate, material: &KeyMaterial) -> Result<(), DomainError>;
    /// Writes only what the UI lists (state, last error), keeping any stored files.
    async fn record(&self, cert: &Certificate) -> Result<(), DomainError>;
    /// Removing a missing id is not an error.
    async fn delete(&self, id: &CertificateId) -> Result<(), DomainError>;
}
