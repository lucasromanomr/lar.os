//! Cloudflare and local network inputs shared by app-address settings.

use std::{
    fmt,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::Arc,
};

use lar_domain::DomainError;
use lar_domain::certificates::{ApiToken, NetworkIdentity};
use lar_domain::cloudflare::{CloudflareCredential, TunnelApi, TunnelStore};

/// The tunnel and LarOS HTTP listener used by app-address discovery and activation.
#[derive(Clone)]
pub struct AppAddressTunnel {
    pub(super) api: Arc<dyn TunnelApi>,
    pub(super) tokens: Arc<dyn CloudflareCredential>,
    pub(super) tunnels: Arc<dyn TunnelStore>,
    pub(super) network: Arc<dyn NetworkIdentity>,
    http_listener: SocketAddr,
}

impl fmt::Debug for AppAddressTunnel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppAddressTunnel").finish_non_exhaustive()
    }
}

impl AppAddressTunnel {
    /// Reuses the tunnel stores, machine address inventory and configured HTTP bind address.
    pub fn new(
        api: Arc<dyn TunnelApi>,
        tokens: Arc<dyn CloudflareCredential>,
        tunnels: Arc<dyn TunnelStore>,
        network: Arc<dyn NetworkIdentity>,
        http_listener: SocketAddr,
    ) -> Self {
        Self {
            api,
            tokens,
            tunnels,
            network,
            http_listener,
        }
    }

    // Discovery stays readable when the saved grant needs a new sign-in.
    pub(super) async fn discovery_token(&self) -> Result<Option<ApiToken>, DomainError> {
        match self.tokens.token().await {
            Err(error) if error.code() == Some("cloudflare_reconnect_needed") => Ok(None),
            other => other,
        }
    }

    pub(super) fn http_port(&self) -> u16 {
        self.http_listener.port()
    }

    pub(super) fn supports_loopback(&self) -> bool {
        self.http_listener.ip().is_loopback() || self.http_listener.ip().is_unspecified()
    }

    pub(super) fn loopback(&self) -> String {
        let ip = match self.http_listener.ip() {
            ip if ip.is_loopback() => ip,
            IpAddr::V6(ip) if ip.is_unspecified() => Ipv6Addr::LOCALHOST.into(),
            _ => Ipv4Addr::LOCALHOST.into(),
        };
        format!("http://{}", SocketAddr::new(ip, self.http_port()))
    }
}
