//! Use case: change the wildcard address default for future installs.

use std::sync::Arc;

use lar_domain::{DomainError, cloudflare::AppAddressStore};

use super::TunnelLock;

/// Changes the local install default under the same lock as wildcard activation and removal.
#[derive(Clone)]
pub struct SetAutoNewApps {
    settings: Arc<dyn AppAddressStore>,
    lock: TunnelLock,
}

impl std::fmt::Debug for SetAutoNewApps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetAutoNewApps").finish_non_exhaustive()
    }
}

impl SetAutoNewApps {
    /// Uses the shared lock so a change cannot race with activation or rollback of a disable.
    pub fn new(settings: Arc<dyn AppAddressStore>, lock: TunnelLock) -> Self {
        Self { settings, lock }
    }

    /// Saves the preference without changing addresses of installed apps.
    pub async fn execute(&self, enabled: bool) -> Result<(), DomainError> {
        let _turn = self.lock.acquire().await;
        self.settings.set_auto_new_apps(enabled).await
    }
}
