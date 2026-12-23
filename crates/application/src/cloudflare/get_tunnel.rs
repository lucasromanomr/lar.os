//! Use case: the tunnel screen.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::cloudflare::{
    CloudflareCredential, CloudflareDisplayName, ConnectorState, CredentialStatus, TunnelApi,
    TunnelConnector, TunnelStore,
};

/// What the UI shows about the tunnel. The token never leaves the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TunnelOverview {
    /// Present while a token is saved.
    pub tunnel_id: Option<String>,
    /// Fresh tunnel name from Cloudflare, if available.
    pub tunnel_name: Option<CloudflareDisplayName>,
    /// Account name saved when connecting, if known.
    pub account_name: Option<CloudflareDisplayName>,
    pub connector: ConnectorState,
    /// Saved credential type and reconnect state.
    pub credential: CredentialStatus,
    /// Open connections to Cloudflare's edge, as Cloudflare reports them;
    /// `None` without a token or when the API could not be asked.
    pub connections: Option<u32>,
    /// Whether LarOS created the saved tunnel.
    pub created_by_laros: bool,
}

/// Use case: read the saved tunnel and the connector's state.
#[derive(Clone)]
pub struct GetTunnel {
    store: Arc<dyn TunnelStore>,
    connector: Arc<dyn TunnelConnector>,
    tokens: Arc<dyn CloudflareCredential>,
    api: Arc<dyn TunnelApi>,
}

impl std::fmt::Debug for GetTunnel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetTunnel").finish_non_exhaustive()
    }
}

impl GetTunnel {
    pub fn new(
        store: Arc<dyn TunnelStore>,
        connector: Arc<dyn TunnelConnector>,
        tokens: Arc<dyn CloudflareCredential>,
        api: Arc<dyn TunnelApi>,
    ) -> Self {
        Self {
            store,
            connector,
            tokens,
            api,
        }
    }

    pub async fn execute(&self) -> Result<TunnelOverview, DomainError> {
        // The connector can be changing during a poll, but saved details must
        // always describe the same tunnel token.
        let tunnel = self.store.load_saved().await?;
        let created_by_laros = tunnel.as_ref().is_some_and(|saved| saved.created_by_laros);
        let token = if tunnel.is_some() {
            self.tokens.token().await.ok().flatten()
        } else {
            None
        };
        let credential = self.tokens.status().await?;
        let details = match (&token, &tunnel) {
            (Some(token), Some(tunnel)) => self.api.details(token, &tunnel.token).await.ok(),
            _ => None,
        };
        let connections = details.as_ref().map(|details| details.connections);
        Ok(TunnelOverview {
            tunnel_id: tunnel.as_ref().map(|saved| saved.token.tunnel_id().to_owned()),
            tunnel_name: details.and_then(|details| details.name),
            account_name: tunnel.and_then(|saved| saved.account_name),
            connector: self.connector.state().await?,
            credential,
            connections,
            created_by_laros,
        })
    }
}
