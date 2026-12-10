//! Use case: disconnect from the tailnet, staying signed in.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::tailscale::TailscaleClient;

/// Use case: disconnect from the tailnet, staying signed in.
#[derive(Clone)]
pub struct DisconnectTailscale {
    client: Arc<dyn TailscaleClient>,
}

impl std::fmt::Debug for DisconnectTailscale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DisconnectTailscale").finish_non_exhaustive()
    }
}

impl DisconnectTailscale {
    pub fn new(client: Arc<dyn TailscaleClient>) -> Self {
        Self { client }
    }

    pub async fn execute(&self) -> Result<(), DomainError> {
        super::require_service(self.client.as_ref()).await?;
        self.client.down().await
    }
}
