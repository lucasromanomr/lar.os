//! Use case: save a tunnel token and run the connector with it.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::cloudflare::{TunnelConnector, TunnelStore, TunnelToken};

use super::TunnelLock;
use crate::gateway::ProxyTrust;

/// Use case: turn the tunnel on, or switch it to a new token. The connector is
/// recreated, and the gateway starts trusting `CF-Connecting-IP` from loopback.
/// When the token cannot be saved, the connector goes back to what was saved
/// before (or away), so what runs always matches what is stored.
#[derive(Clone)]
pub struct SetTunnel {
    store: Arc<dyn TunnelStore>,
    connector: Arc<dyn TunnelConnector>,
    trust: ProxyTrust,
    lock: TunnelLock,
}

impl std::fmt::Debug for SetTunnel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetTunnel").finish_non_exhaustive()
    }
}

impl SetTunnel {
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

    pub async fn execute(&self, token: TunnelToken) -> Result<(), DomainError> {
        let _turn = self.lock.acquire().await;
        let previous = self.store.load().await?;
        self.connector.start(&token).await?;
        if let Err(e) = self.store.save(&token).await {
            let undo = match &previous {
                Some(old) => self.connector.start(old).await,
                None => self.connector.stop().await,
            };
            if let Err(undo) = undo {
                tracing::error!(error = %undo, "tunnel connector not put back after a failed save");
            }
            return Err(e);
        }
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

        SetTunnel::new(
            store.clone(),
            connector.clone(),
            trust.clone(),
            TunnelLock::default(),
        )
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

        RemoveTunnel::new(
            store.clone(),
            connector.clone(),
            trust.clone(),
            TunnelLock::default(),
        )
        .execute()
        .await
        .unwrap();
        let off = get.execute().await.unwrap();
        assert_eq!((off.tunnel_id, off.connector), (None, ConnectorState::Absent));
        assert!(!trust.cloudflare());
    }

    #[tokio::test]
    async fn a_failed_save_takes_the_new_connector_down() {
        let store = Arc::new(FakeStore::default());
        *store.fail_save().lock().unwrap() = true;
        let connector = Arc::new(FakeConnector::default());
        let trust = ProxyTrust::default();
        let set = SetTunnel::new(
            store.clone(),
            connector.clone(),
            trust.clone(),
            TunnelLock::default(),
        );
        assert!(set.execute(token()).await.is_err());
        assert_eq!(*connector.state.lock().unwrap(), ConnectorState::Absent);
        assert!(!trust.cloudflare());
    }

    #[tokio::test]
    async fn a_failed_save_puts_the_previous_token_back() {
        let store = Arc::new(FakeStore::default());
        let old = token();
        store.save(&old).await.unwrap();
        *store.fail_save().lock().unwrap() = true;
        let connector = Arc::new(FakeConnector::default());
        let set = SetTunnel::new(
            store.clone(),
            connector.clone(),
            ProxyTrust::default(),
            TunnelLock::default(),
        );
        assert!(set.execute(token()).await.is_err());
        assert_eq!(
            connector.started.lock().unwrap().len(),
            2,
            "new, then the old one again"
        );
        assert_eq!(*connector.state.lock().unwrap(), ConnectorState::Running);
        assert_eq!(store.load().await.unwrap(), Some(old));
    }
}
