//! Use case: read the domain setup.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::{AcmeSettings, AcmeSettingsStore};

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
}

impl std::fmt::Debug for GetAcmeSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetAcmeSettings").finish_non_exhaustive()
    }
}

impl GetAcmeSettings {
    pub fn new(store: Arc<dyn AcmeSettingsStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self) -> Result<AcmeOverview, DomainError> {
        Ok(AcmeOverview {
            settings: self.store.load().await?,
            cloudflare_token_saved: self.store.load_cloudflare_token().await?.is_some(),
        })
    }
}
