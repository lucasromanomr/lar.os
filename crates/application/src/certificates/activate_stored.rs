use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::{CertificateStore, ServingCertificates};

/// Use case: at startup, hand every stored certificate to the HTTPS listener.
/// One broken certificate is logged by the caller and does not stop the others.
#[derive(Clone)]
pub struct ActivateStoredCertificates {
    store: Arc<dyn CertificateStore>,
    serving: Arc<dyn ServingCertificates>,
}

impl std::fmt::Debug for ActivateStoredCertificates {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActivateStoredCertificates")
            .finish_non_exhaustive()
    }
}

impl ActivateStoredCertificates {
    pub fn new(store: Arc<dyn CertificateStore>, serving: Arc<dyn ServingCertificates>) -> Self {
        Self { store, serving }
    }

    /// Ids that failed to load or install, with the reason.
    pub async fn execute(&self) -> Result<Vec<(String, DomainError)>, DomainError> {
        let mut failed = Vec::new();
        for cert in self.store.list().await? {
            let result = match self.store.load(&cert.id).await {
                Ok(Some((cert, material))) => self.serving.install(&cert, &material),
                Ok(None) => Ok(()),
                Err(e) => Err(e),
            };
            if let Err(e) = result {
                failed.push((cert.id.to_string(), e));
            }
        }
        Ok(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::super::EnableLocalHttps;
    use super::super::fake::Fakes;
    use super::*;

    #[tokio::test]
    async fn installs_what_is_stored() {
        let f = Fakes::default();
        EnableLocalHttps::new(f.issuer()).execute().await.unwrap();
        let failed = ActivateStoredCertificates::new(f.store.clone(), f.serving.clone())
            .execute()
            .await
            .unwrap();
        assert!(failed.is_empty());
        assert_eq!(f.calls().iter().filter(|c| *c == "install local").count(), 2);
    }
}
