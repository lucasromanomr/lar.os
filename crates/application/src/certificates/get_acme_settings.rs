//! Use case: read the domain setup.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::{AcmeSettings, AcmeSettingsStore};
use lar_domain::cloudflare::{CloudflareCredential, CredentialKind};

/// What the UI shows about the domain setup. The token itself never comes back.
#[derive(Debug, Clone)]
pub struct AcmeOverview {
    pub settings: Option<AcmeSettings>,
    pub cloudflare_token_saved: bool,
}

/// Use case: the current domain setup.
#[derive(Clone)]
pub struct GetAcmeSettings {
    store: Arc<dyn AcmeSettingsStore>,
    credential: Arc<dyn CloudflareCredential>,
}

impl std::fmt::Debug for GetAcmeSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetAcmeSettings").finish_non_exhaustive()
    }
}

impl GetAcmeSettings {
    pub fn new(store: Arc<dyn AcmeSettingsStore>, credential: Arc<dyn CloudflareCredential>) -> Self {
        Self { store, credential }
    }

    pub async fn execute(&self) -> Result<AcmeOverview, DomainError> {
        Ok(AcmeOverview {
            settings: self.store.load().await?,
            cloudflare_token_saved: self.credential.status().await?.kind != CredentialKind::None,
        })
    }
}
