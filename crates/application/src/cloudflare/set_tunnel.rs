//! Use case: save a tunnel token and run the connector with it.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::cloudflare::{TunnelConnector, TunnelStore, TunnelToken};

use crate::gateway::ProxyTrust;

/// Use case: turn the tunnel on, or switch it to a new token. The connector is
/// recreated, and the gateway starts trusting `CF-Connecting-IP` from loopback.
#[derive(Clone)]
pub struct SetTunnel {
    store: Arc<dyn TunnelStore>,
    connector: Arc<dyn TunnelConnector>,
    trust: ProxyTrust,
}

impl std::fmt::Debug for SetTunnel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetTunnel").finish_non_exhaustive()
    }
}

impl SetTunnel {
    pub fn new(store: Arc<dyn TunnelStore>, connector: Arc<dyn TunnelConnector>, trust: ProxyTrust) -> Self {
        Self {
            store,
            connector,
            trust,
        }
    }

    pub async fn execute(&self, token: TunnelToken) -> Result<(), DomainError> {
        self.connector.start(&token).await?;
        self.store.save(&token).await?;
        self.trust.set_cloudflare(true);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::cloudflare::ConnectorState;

    use super::super::fake::{FakeApi, FakeConnector, FakeStore, FakeTokens, ID, token};
    use super::super::{GetTunnel, RemoveTunnel};
    use super::*;

    #[tokio::test]
    async fn on_and_off() {
        let store = Arc::new(FakeStore::default());
        let connector = Arc::new(FakeConnector::default());
        let trust = ProxyTrust::default();
        let get = GetTunnel::new(
            store.clone(),
            connector.clone(),
            Arc::new(FakeTokens::with_token()),
            Arc::new(FakeApi::default()),
        );
        let off = get.execute().await.unwrap();
        assert_eq!((off.tunnel_id, off.connections), (None, None));

        SetTunnel::new(store.clone(), connector.clone(), trust.clone())
            .execute(token())
            .await
            .unwrap();
        let on = get.execute().await.unwrap();
        assert_eq!(
            (on.tunnel_id.as_deref(), on.connector),
            (Some(ID), ConnectorState::Running)
        );
        assert_eq!((on.api_token_configured, on.connections), (true, Some(4)));
        assert!(trust.cloudflare());

        RemoveTunnel::new(store.clone(), connector.clone(), trust.clone())
            .execute()
            .await
            .unwrap();
        let off = get.execute().await.unwrap();
        assert_eq!((off.tunnel_id, off.connector), (None, ConnectorState::Absent));
        assert!(!trust.cloudflare());
    }
}
