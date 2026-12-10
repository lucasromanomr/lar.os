use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::{CertificateId, CertificateStore, ServingCertificates};

/// Use case: stop serving the local certificate and forget the authority. Devices
/// that installed it will have to install a new one if HTTPS is turned on again.
#[derive(Clone)]
pub struct DisableLocalHttps {
    store: Arc<dyn CertificateStore>,
    serving: Arc<dyn ServingCertificates>,
}

impl std::fmt::Debug for DisableLocalHttps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DisableLocalHttps").finish_non_exhaustive()
    }
}

impl DisableLocalHttps {
    pub fn new(store: Arc<dyn CertificateStore>, serving: Arc<dyn ServingCertificates>) -> Self {
        Self { store, serving }
    }

    pub async fn execute(&self) -> Result<(), DomainError> {
        let id = CertificateId::local();
        self.serving.remove(&id);
        self.store.delete(&id).await?;
        self.store.delete_ca().await
    }
}

#[cfg(test)]
mod tests {
    use super::super::EnableLocalHttps;
    use super::super::fake::Fakes;
    use super::*;

    #[tokio::test]
    async fn removes_certificate_and_authority() {
        let f = Fakes::default();
        EnableLocalHttps::new(f.issuer()).execute().await.unwrap();
        DisableLocalHttps::new(f.store.clone(), f.serving.clone())
            .execute()
            .await
            .unwrap();
        assert!(f.store.load_ca().await.unwrap().is_none());
        assert!(f.store.list().await.unwrap().is_empty());
        assert!(f.calls().contains(&"remove local".to_owned()));
    }
}
