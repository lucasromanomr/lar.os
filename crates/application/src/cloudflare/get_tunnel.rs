//! Use case: the tunnel screen.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::cloudflare::{CloudflareCredential, ConnectorState, TunnelApi, TunnelConnector, TunnelStore};

/// What the UI shows about the tunnel. The token never leaves the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TunnelOverview {
    /// Present while a token is saved.
    pub tunnel_id: Option<String>,
    pub connector: ConnectorState,
    /// A Cloudflare API token is saved, so host names can be published.
    pub api_token_configured: bool,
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
        // The overview can briefly mix snapshots during a change. Polling must
        // keep working while the connector is being installed or replaced.
        let tunnel = self.store.load().await?;
        let created_by_laros = self.store.created_by_laros().await?;
        let token = self.tokens.token().await?;
        let connections = match (&token, &tunnel) {
            (Some(token), Some(tunnel)) => self.api.connections(token, tunnel).await.ok(),
            _ => None,
        };
        Ok(TunnelOverview {
            tunnel_id: tunnel.map(|t| t.tunnel_id().to_owned()),
            connector: self.connector.state().await?,
            api_token_configured: token.is_some(),
            connections,
            created_by_laros,
        })
    }
}
