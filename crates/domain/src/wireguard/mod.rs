//! WireGuard VPN run by LarOS itself: the server's settings, its devices
//! (peers), the configuration files built from them and the checks that keep
//! it from clashing with another VPN on the machine (`docs/features/wireguard.md`).

mod client;
mod config;
mod endpoint;
mod key;
mod net;
mod notice;
mod ports;
mod settings;

pub use client::{ClientName, WgClient, WgClientId};
pub use config::{ServerConfig, client_config, server_config};
pub use endpoint::Endpoint;
pub use key::{KeyPair, PublicKey, SecretKey};
pub use net::Ipv4Net;
pub use notice::{ForeignTunnel, HostRoute, check_port, check_subnet, suggest_port, suggest_subnet};
pub use ports::{KeyMaker, PeerStats, WireguardHost, WireguardLink, WireguardStore};
pub use settings::{DnsServers, ServerSettings, StoredServer};

/// Name of LarOS's own WireGuard interface (at most 15 characters).
pub const INTERFACE: &str = "larwg0";
