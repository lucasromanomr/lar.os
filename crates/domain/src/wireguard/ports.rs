//! Ports of the WireGuard feature: its records, the host's WireGuard tools
//! and key generation.

use std::net::Ipv4Addr;

use async_trait::async_trait;
use time::OffsetDateTime;

use super::{
    ClientName, ForeignTunnel, HostRoute, KeyPair, PublicKey, SecretKey, ServerConfig, StoredServer,
    WgClient, WgClientId,
};
use crate::DomainError;

/// Port: the server and its devices in the database.
#[async_trait]
pub trait WireguardStore: Send + Sync {
    /// `None` until the owner sets the server up for the first time.
    async fn server(&self) -> Result<Option<StoredServer>, DomainError>;
    async fn save_server(&self, server: &StoredServer) -> Result<(), DomainError>;
    /// Every device, oldest first.
    async fn clients(&self) -> Result<Vec<WgClient>, DomainError>;
    /// Adds a device. A name already used is `wireguard_client_name_taken`.
    async fn insert_client(
        &self,
        name: &ClientName,
        address: Ipv4Addr,
        keys: &KeyPair,
        preshared: &SecretKey,
    ) -> Result<WgClient, DomainError>;
    /// `NotFound` when no device has `id`.
    async fn set_client_enabled(&self, id: WgClientId, enabled: bool) -> Result<(), DomainError>;
    /// `NotFound` when no device has `id`.
    async fn delete_client(&self, id: WgClientId) -> Result<(), DomainError>;
}

/// Port: fresh keys from a secure random source.
pub trait KeyMaker: Send + Sync {
    fn pair(&self) -> Result<KeyPair, DomainError>;
    fn preshared(&self) -> Result<SecretKey, DomainError>;
}

/// What the kernel reports for one peer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerStats {
    pub public_key: PublicKey,
    /// Where the device last connected from (`203.0.113.7:4321`).
    pub endpoint: Option<String>,
    pub latest_handshake: Option<OffsetDateTime>,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

/// LarOS's interface as the host sees it now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WireguardLink {
    /// The interface exists and is up.
    pub running: bool,
    pub listen_port: Option<u16>,
    pub peers: Vec<PeerStats>,
}

/// Port: the machine's WireGuard (`wg`, `wg-quick`, systemd, the routing table).
#[async_trait]
pub trait WireguardHost: Send + Sync {
    /// `wg` and `wg-quick` are installed.
    async fn tools_installed(&self) -> bool;
    /// Installs `wireguard-tools` with the system package manager.
    async fn install_tools(&self) -> Result<(), DomainError>;
    /// LarOS's interface now; not running when it does not exist.
    async fn link(&self) -> Result<WireguardLink, DomainError>;
    /// Writes the configuration and brings the interface up. `restart` is for
    /// changes of port or network; otherwise a running interface takes the
    /// new peers live, without dropping connected devices.
    async fn apply(&self, config: &ServerConfig, restart: bool) -> Result<(), DomainError>;
    /// Brings the interface down and keeps it down after a reboot.
    async fn stop(&self) -> Result<(), DomainError>;
    /// Other WireGuard interfaces on the host, with their ports.
    async fn foreign_interfaces(&self) -> Result<Vec<ForeignTunnel>, DomainError>;
    /// IPv4 networks the machine routes.
    async fn routes(&self) -> Result<Vec<HostRoute>, DomainError>;
}
