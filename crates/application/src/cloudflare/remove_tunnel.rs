//! Use case: turn the tunnel off.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::cloudflare::{TunnelConnector, TunnelStore};

use super::TunnelLock;
use crate::gateway::ProxyTrust;

/// Use case: stop the connector and forget the token. Publications stay saved.
#[derive(Clone)]
pub struct RemoveTunnel {
    store: Arc<dyn TunnelStore>,
    connector: Arc<dyn TunnelConnector>,
    trust: ProxyTrust,
    lock: TunnelLock,
}

impl std::fmt::Debug for RemoveTunnel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoveTunnel").finish_non_exhaustive()
    }
}

impl RemoveTunnel {
    pub fn new(
        store: Arc<dyn TunnelStore>,
        connector: Arc<dyn TunnelConnector>,
        trust: ProxyTrust,
        lock: TunnelLock,
    ) -> Self {
        Self {
            store,
            connector,
            trust,
            lock,
        }
    }

    pub async fn execute(&self) -> Result<(), DomainError> {
        let _turn = self.lock.acquire().await;
        // Stop believing the header first: from here on loopback is just loopback.
        self.trust.set_cloudflare(false);
        self.connector.stop().await?;
        self.store.clear().await
    }
}
