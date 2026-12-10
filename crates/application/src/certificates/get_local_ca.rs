use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::{CertificateStore, NetworkIdentity, apple_profile};

/// The local authority's certificate, in the two shapes devices install.
#[derive(Debug, Clone)]
pub struct LocalCaDownload {
    /// DER, for Android, Windows and macOS.
    pub der: Vec<u8>,
    /// `.mobileconfig` profile for iPhone and iPad.
    pub apple_profile: String,
}

/// Use case: what a device needs to trust LarOS's local HTTPS. `NotFound` while it is off.
#[derive(Clone)]
pub struct GetLocalCa {
    store: Arc<dyn CertificateStore>,
    network: Arc<dyn NetworkIdentity>,
}

impl std::fmt::Debug for GetLocalCa {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetLocalCa").finish_non_exhaustive()
    }
}

impl GetLocalCa {
    pub fn new(store: Arc<dyn CertificateStore>, network: Arc<dyn NetworkIdentity>) -> Self {
        Self { store, network }
    }

    pub async fn execute(&self) -> Result<LocalCaDownload, DomainError> {
        let ca = self
            .store
            .load_ca()
            .await?
            .ok_or_else(|| DomainError::NotFound("local certificate authority".into()))?;
        let profile = apple_profile(&ca.cert_der, &ca.fingerprint, &self.network.hostname()?);
        Ok(LocalCaDownload {
            der: ca.cert_der,
            apple_profile: profile,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::EnableLocalHttps;
    use super::super::fake::Fakes;
    use super::*;

    #[tokio::test]
    async fn not_found_while_off_then_both_shapes() {
        let f = Fakes::default();
        let get = GetLocalCa::new(f.store.clone(), f.network.clone());
        assert!(matches!(get.execute().await, Err(DomainError::NotFound(_))));
        EnableLocalHttps::new(f.issuer()).execute().await.unwrap();
        let download = get.execute().await.unwrap();
        assert_eq!(download.der, b"ca-der");
        assert!(download.apple_profile.contains("LarOS lar (local)"));
    }
}
