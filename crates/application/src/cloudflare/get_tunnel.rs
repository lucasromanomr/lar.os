//! Use case: the tunnel screen.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::cloudflare::{ConnectorState, TunnelConnector, TunnelStore};

/// What the UI shows about the tunnel. The token never leaves the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TunnelOverview {
    /// Present while a token is saved.
    pub tunnel_id: Option<String>,
    pub connector: ConnectorState,
}

/// Use case: read the saved tunnel and the connector's state.
#[derive(Clone)]
pub struct GetTunnel {
    store: Arc<dyn TunnelStore>,
    connector: Arc<dyn TunnelConnector>,
}

impl std::fmt::Debug for GetTunnel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetTunnel").finish_non_exhaustive()
    }
}

impl GetTunnel {
    pub fn new(store: Arc<dyn TunnelStore>, connector: Arc<dyn TunnelConnector>) -> Self {
        Self { store, connector }
    }

    pub async fn execute(&self) -> Result<TunnelOverview, DomainError> {
        Ok(TunnelOverview {
            tunnel_id: self.store.load().await?.map(|t| t.tunnel_id().to_owned()),
            connector: self.connector.state().await?,
        })
    }
}
