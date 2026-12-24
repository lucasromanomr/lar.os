//! Use case: put the tunnel back after LarOS starts.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::cloudflare::{ConnectorState, TunnelConnector, TunnelStore};

use super::TunnelLock;
use crate::gateway::ProxyTrust;

/// Use case: run once at startup. With a saved token the gateway trusts the
/// connector again, and a connector that went missing (Docker reset) is
/// recreated. Without a saved token, a connector left behind (an erased or
/// reinstalled LarOS) is removed, so it cannot publish a server nobody set up.
/// `true` when it had to be recreated.
#[derive(Clone)]
pub struct RestoreTunnel {
    store: Arc<dyn TunnelStore>,
    connector: Arc<dyn TunnelConnector>,
    trust: ProxyTrust,
    lock: TunnelLock,
}

impl std::fmt::Debug for RestoreTunnel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RestoreTunnel").finish_non_exhaustive()
    }
}

impl RestoreTunnel {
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

    pub async fn execute(&self) -> Result<bool, DomainError> {
        // Held through the image pull: a remove waits instead of being undone.
        let _turn = self.lock.acquire().await;
        let Some(token) = self.store.load().await? else {
            // Only a connector that exists: without Docker there is nothing to remove.
            if !matches!(
                self.connector.state().await?,
                ConnectorState::Absent | ConnectorState::DockerUnavailable
            ) {
                tracing::warn!("removing a Cloudflare connector LarOS has no tunnel for");
                self.connector.stop().await?;
            }
            return Ok(false);
        };
        self.trust.set_cloudflare(true);
        if self.connector.state().await? != ConnectorState::Absent {
            return Ok(false);
        }
        self.connector.start(&token).await?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::{FakeConnector, FakeStore, token};
    use super::*;

    #[tokio::test]
    async fn removes_a_connector_left_by_an_erased_installation() {
        let connector = Arc::new(FakeConnector::default());
        connector.start(&token()).await.unwrap();
        let trust = ProxyTrust::default();
        let restore = RestoreTunnel::new(
            Arc::new(FakeStore::default()),
            connector.clone(),
            trust.clone(),
            TunnelLock::default(),
        );
        assert!(!restore.execute().await.unwrap());
        assert_eq!(connector.state().await.unwrap(), ConnectorState::Absent);
        assert!(!trust.cloudflare());
    }

    #[tokio::test]
    async fn recreates_only_a_missing_connector() {
        let store = Arc::new(FakeStore::default());
        let connector = Arc::new(FakeConnector::default());
        let trust = ProxyTrust::default();
        let restore = RestoreTunnel::new(
            store.clone(),
            connector.clone(),
            trust.clone(),
            TunnelLock::default(),
        );
        assert!(!restore.execute().await.unwrap(), "no token, nothing to do");
        assert!(!trust.cloudflare());

        store.save(&token()).await.unwrap();
        assert!(restore.execute().await.unwrap());
        assert!(trust.cloudflare());
        assert!(!restore.execute().await.unwrap(), "already running");
        assert_eq!(connector.started.lock().unwrap().len(), 1);
    }
}
