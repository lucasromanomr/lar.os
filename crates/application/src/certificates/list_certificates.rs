use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::{Certificate, CertificateStore};

/// Use case: every certificate LarOS holds, soonest to expire first.
#[derive(Clone)]
pub struct ListCertificates {
    store: Arc<dyn CertificateStore>,
}

impl std::fmt::Debug for ListCertificates {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListCertificates").finish_non_exhaustive()
    }
}

impl ListCertificates {
    pub fn new(store: Arc<dyn CertificateStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self) -> Result<Vec<Certificate>, DomainError> {
        let mut certs = self.store.list().await?;
        certs.sort_by_key(|c| c.not_after);
        Ok(certs)
    }
}
