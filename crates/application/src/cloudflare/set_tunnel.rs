//! Use case: save a tunnel token and run the connector with it.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::cloudflare::{CloudflareDisplayName, TunnelConnector, TunnelStore, TunnelToken};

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
    pub(super) lock: TunnelLock,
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

    /// Starts and saves a manually supplied connector token.
    pub async fn execute(&self, token: TunnelToken) -> Result<(), DomainError> {
        let _turn = self.lock.acquire().await;
        let previous = self.store.load().await?;
        self.start_and_save(&token, previous.as_ref(), None, false).await
    }

    /// Applies a token while the caller holds the shared tunnel lock.
    pub(super) async fn start_and_save(
        &self,
        token: &TunnelToken,
        previous: Option<&TunnelToken>,
        account_name: Option<&CloudflareDisplayName>,
        created: bool,
    ) -> Result<(), DomainError> {
        if let Err(error) = self.apply(token, account_name, created).await {
            if let Some(old) = previous {
                if self.connector.start(old).await.is_err() {
                    tracing::error!("could not put back the tunnel connector after setup failed");
                }
            } else {
                self.stop_uncommitted().await;
            }
            return Err(error);
        }
        self.trust.set_cloudflare(true);
        Ok(())
    }

    /// Removes a connector left by an unsuccessful first-time setup.
    pub(super) async fn stop_uncommitted(&self) {
        if self.connector.stop().await.is_err() {
            tracing::error!("could not stop the tunnel connector after setup failed");
        }
    }

    async fn apply(
        &self,
        token: &TunnelToken,
        account_name: Option<&CloudflareDisplayName>,
        created: bool,
    ) -> Result<(), DomainError> {
        self.connector.start(token).await?;
        self.store.save_connection(token, account_name, created).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::cloudflare::ConnectorState;

    use super::super::connect_fake::FakeAdmin;
    use super::super::fake::{
        FakeAddressStore, FakeApi, FakeConnector, FakeStore, FakeTokens, ID, alternate_token, token,
    };
    use super::super::{GetTunnel, RemoveTunnel};
    use super::*;

    #[tokio::test]
    async fn on_and_off() {
        let store = Arc::new(FakeStore::default());
        let connector = Arc::new(FakeConnector::default());
        let trust = ProxyTrust::default();
        let lock = TunnelLock::default();
        let get = GetTunnel::new(
            store.clone(),
            connector.clone(),
            Arc::new(FakeTokens::with_token()),
            Arc::new(FakeApi::default()),
        );
        let off = get.execute().await.unwrap();
        assert_eq!((off.tunnel_id, off.connections), (None, None));

        SetTunnel::new(store.clone(), connector.clone(), trust.clone(), lock.clone())
            .execute(token())
            .await
            .unwrap();
        let on = get.execute().await.unwrap();
        assert_eq!(
            (on.tunnel_id.as_deref(), on.connector),
            (Some(ID), ConnectorState::Running)
        );
        assert_eq!(on.credential.kind, lar_domain::cloudflare::CredentialKind::ApiKey);
        assert_eq!(on.connections, Some(4));
        assert!(trust.cloudflare());

        RemoveTunnel::new(
            store.clone(),
            connector.clone(),
            trust.clone(),
            lock,
            Arc::new(FakeTokens::default()),
            Arc::new(FakeAdmin::default()),
            Arc::new(FakeAddressStore::default()),
            super::super::PublicationResources::new(
                Arc::new(FakeApi::default()),
                Arc::new(super::super::fake::FakePublications::default()),
            ),
        )
        .execute(false)
        .await
        .unwrap();
        let off = get.execute().await.unwrap();
        assert_eq!((off.tunnel_id, off.connector), (None, ConnectorState::Absent));
        assert!(!trust.cloudflare());
    }

    #[tokio::test]
    async fn cloudflare_failure_keeps_the_cached_account_until_manual_replacement() {
        let store = Arc::new(FakeStore::default());
        let connector = Arc::new(FakeConnector::default());
        let api = Arc::new(FakeApi::default());
        let get = GetTunnel::new(
            store.clone(),
            connector.clone(),
            Arc::new(FakeTokens::with_token()),
            api.clone(),
        );
        let name = CloudflareDisplayName::new("Home account");
        store
            .save_connection(&token(), name.as_ref(), true)
            .await
            .unwrap();

        let available = get.execute().await.unwrap();
        assert_eq!(available.account_name, name);
        assert_eq!(available.tunnel_name.unwrap().as_str(), "LarOS Home");
        assert_eq!(available.connections, Some(4));

        *api.fail_details.lock().unwrap() = true;
        let offline = get.execute().await.unwrap();
        assert_eq!(offline.account_name, name);
        assert!(offline.tunnel_name.is_none());
        assert!(offline.connections.is_none());

        let manual = alternate_token();
        SetTunnel::new(store, connector, ProxyTrust::default(), TunnelLock::default())
            .execute(manual.clone())
            .await
            .unwrap();
        let replaced = get.execute().await.unwrap();
        assert_eq!(replaced.tunnel_id.as_deref(), Some(manual.tunnel_id()));
        assert!(replaced.account_name.is_none());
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
