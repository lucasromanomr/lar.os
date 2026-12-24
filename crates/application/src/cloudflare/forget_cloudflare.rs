//! Use case: leave Cloudflare for good before LarOS's state is erased.

use std::sync::Arc;

use lar_domain::cloudflare::{CloudflareCredential, TunnelConnector, TunnelStore};

use super::TunnelLock;
use crate::gateway::ProxyTrust;

/// Stops the connector and forgets the tunnel token and the API credential, revoking a
/// Cloudflare sign-in. Nothing on the Cloudflare account itself is deleted.
#[derive(Clone)]
pub struct ForgetCloudflare {
    store: Arc<dyn TunnelStore>,
    connector: Arc<dyn TunnelConnector>,
    trust: ProxyTrust,
    lock: TunnelLock,
    credential: Arc<dyn CloudflareCredential>,
}

impl std::fmt::Debug for ForgetCloudflare {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ForgetCloudflare").finish_non_exhaustive()
    }
}

impl ForgetCloudflare {
    /// Uses the shared tunnel lock, so no other tunnel change can bring the connector back.
    pub fn new(
        store: Arc<dyn TunnelStore>,
        connector: Arc<dyn TunnelConnector>,
        trust: ProxyTrust,
        lock: TunnelLock,
        credential: Arc<dyn CloudflareCredential>,
    ) -> Self {
        Self {
            store,
            connector,
            trust,
            lock,
            credential,
        }
    }

    /// Tries every step even when an earlier one fails: the caller is past the point of
    /// stopping, and a connector left behind is removed on the next start.
    pub async fn execute(&self) {
        let _turn = self.lock.acquire().await;
        self.trust.set_cloudflare(false);
        if let Err(error) = self.connector.stop().await {
            tracing::warn!(%error, "could not remove the Cloudflare connector");
        }
        if let Err(error) = self.store.clear().await {
            tracing::warn!(%error, "could not forget the Cloudflare tunnel");
        }
        if let Err(error) = self.credential.forget().await {
            tracing::warn!(%error, "could not forget the Cloudflare credential");
        }
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::cloudflare::ConnectorState;

    use super::super::fake::{FakeConnector, FakeStore, FakeTokens, token};
    use super::*;

    #[tokio::test]
    async fn removes_the_connector_and_every_secret() {
        let store = Arc::new(FakeStore::with_token(token()));
        let connector = Arc::new(FakeConnector::default());
        connector.start(&token()).await.unwrap();
        let credential = Arc::new(FakeTokens::with_token());
        let trust = ProxyTrust::default();
        trust.set_cloudflare(true);
        ForgetCloudflare::new(
            store.clone(),
            connector.clone(),
            trust.clone(),
            TunnelLock::default(),
            credential.clone(),
        )
        .execute()
        .await;
        assert_eq!(connector.state().await.unwrap(), ConnectorState::Absent);
        assert!(store.load().await.unwrap().is_none());
        assert!(credential.token().await.unwrap().is_none());
        assert!(!trust.cloudflare());
    }
}
