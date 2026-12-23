//! Cloudflare operations used to discover, create and delete tunnels.

use async_trait::async_trait;

use super::TunnelToken;
use crate::DomainError;
use crate::certificates::ApiToken;

/// An account the credential can use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TunnelAccount {
    /// Cloudflare account identifier.
    pub id: String,
    /// Account display name.
    pub name: String,
}

/// A zone returned during account discovery.
#[derive(Debug, Clone)]
pub struct AccountZone {
    /// Cloudflare zone identifier.
    pub id: String,
    /// Account reported on the zone, when present.
    pub account: Option<TunnelAccount>,
    /// Whether Cloudflare marks the zone active.
    pub active: bool,
}

/// A tunnel available in the selected Cloudflare account.
#[derive(Debug, Clone)]
pub struct AccountTunnel {
    /// Cloudflare tunnel identifier.
    pub id: String,
    /// Tunnel display name.
    pub name: String,
    /// Whether the tunnel gets its configuration from a local file.
    pub managed_locally: bool,
    /// Whether Cloudflare reports a live connector.
    pub connector_running: bool,
}

/// Remote tunnel administration. Ingress and DNS are read-only here.
#[async_trait]
pub trait TunnelAdmin: Send + Sync {
    /// All visible zones, including their status and account where available.
    async fn zones(&self, token: &ApiToken, account: Option<&str>) -> Result<Vec<AccountZone>, DomainError>;
    /// All visible accounts, for zone responses that omit account information.
    async fn accounts(&self, token: &ApiToken) -> Result<Vec<TunnelAccount>, DomainError>;
    /// Checks that DNS records can be read in the selected zone.
    async fn check_dns(&self, token: &ApiToken, zone: &str) -> Result<(), DomainError>;
    /// Checks that the saved tunnel exists and can be read.
    async fn check_tunnel(&self, token: &ApiToken, account: &str, tunnel: &str) -> Result<(), DomainError>;
    /// Lists tunnels that have not been deleted.
    async fn tunnels(&self, token: &ApiToken, account: &str) -> Result<Vec<AccountTunnel>, DomainError>;
    /// Reads the hostname and service pairs from a tunnel's ingress configuration.
    async fn ingress(
        &self,
        token: &ApiToken,
        account: &str,
        tunnel: &str,
    ) -> Result<Vec<(String, String)>, DomainError>;
    /// Creates a remotely configured tunnel. Returns `None` if the name is taken.
    async fn create(
        &self,
        token: &ApiToken,
        account: &str,
        name: &str,
    ) -> Result<Option<String>, DomainError>;
    /// Reads the connector token for this account and tunnel.
    async fn connector_token(
        &self,
        token: &ApiToken,
        account: &str,
        tunnel: &str,
    ) -> Result<TunnelToken, DomainError>;
    /// Removes connections before deleting a tunnel. An absent tunnel is fine.
    async fn clean_connections(
        &self,
        token: &ApiToken,
        account: &str,
        tunnel: &str,
    ) -> Result<(), DomainError>;
    /// Deletes a tunnel. An absent tunnel is fine.
    async fn delete(&self, token: &ApiToken, account: &str, tunnel: &str) -> Result<(), DomainError>;
}
