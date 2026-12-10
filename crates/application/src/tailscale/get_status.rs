//! Use case: the Tailscale status screen.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::tailscale::{TailscaleClient, TailscaleStatus};

/// Use case: read the client's state on demand.
// shortcut: no 5 s cache; `tailscale status --json` answers in milliseconds.
#[derive(Clone)]
pub struct GetTailscaleStatus {
    client: Arc<dyn TailscaleClient>,
}

impl std::fmt::Debug for GetTailscaleStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetTailscaleStatus").finish_non_exhaustive()
    }
}

impl GetTailscaleStatus {
    pub fn new(client: Arc<dyn TailscaleClient>) -> Self {
        Self { client }
    }

    pub async fn execute(&self) -> Result<TailscaleStatus, DomainError> {
        self.client.status().await
    }
}
