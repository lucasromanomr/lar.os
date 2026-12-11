//! What the WireGuard group receives. Private keys never appear here; they
//! only travel inside a device's `.conf` and QR code.

use lar_application::wireguard::{ClientView, WireguardOverview};
use lar_domain::wireguard::{ForeignTunnel, StoredServer};
use serde::Serialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

/// The whole state of the VPN.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WireguardStatusDto {
    /// `wg` and `wg-quick` exist; without them the group offers to install.
    pub tools_installed: bool,
    /// `null` before the first setup.
    pub server: Option<WireguardServerDto>,
    /// The interface is up now.
    pub running: bool,
    pub clients: Vec<WireguardClientDto>,
    /// Other WireGuard servers on the machine (wg-easy...), left alone.
    pub foreign: Vec<WireguardNeighbourDto>,
    /// A free UDP port and network for the form.
    pub suggested_port: u16,
    pub suggested_subnet: String,
    /// Home networks devices reach in "home network only" mode.
    pub lan: Vec<String>,
}

/// The server's settings as saved.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WireguardServerDto {
    pub enabled: bool,
    pub endpoint: String,
    pub port: u16,
    pub subnet: String,
    /// The server's own address in the tunnel.
    pub address: String,
    pub route_all: bool,
    /// Comma-separated DNS servers, may be empty.
    pub dns: String,
    pub public_key: String,
}

/// A device with its traffic since the interface last started.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WireguardClientDto {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub address: String,
    pub enabled: bool,
    pub created_at: String,
    /// RFC 3339; `null` when it never connected since the interface started.
    pub latest_handshake: Option<String>,
    /// Where it last connected from.
    pub endpoint: Option<String>,
    #[ts(type = "number")]
    pub rx_bytes: u64,
    #[ts(type = "number")]
    pub tx_bytes: u64,
}

/// Another WireGuard server found on the machine.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WireguardNeighbourDto {
    pub name: String,
    /// The container's image; `null` for a host interface.
    pub image: Option<String>,
    pub ports: Vec<u16>,
    pub running: bool,
}

fn rfc3339(t: OffsetDateTime) -> String {
    t.format(&Rfc3339).unwrap_or_default()
}

impl From<&StoredServer> for WireguardServerDto {
    fn from(s: &StoredServer) -> Self {
        Self {
            enabled: s.enabled,
            endpoint: s.settings.endpoint.to_string(),
            port: s.settings.port,
            subnet: s.settings.subnet.to_string(),
            address: s.settings.server_address().to_string(),
            route_all: s.settings.route_all,
            dns: s.settings.dns.joined(),
            public_key: s.keys.public.to_base64(),
        }
    }
}

impl From<ClientView> for WireguardClientDto {
    fn from(v: ClientView) -> Self {
        let c = v.client;
        let stats = v.stats;
        Self {
            id: c.id.0,
            name: c.name.as_str().to_owned(),
            address: c.address.to_string(),
            enabled: c.enabled,
            created_at: rfc3339(c.created_at),
            latest_handshake: stats.as_ref().and_then(|s| s.latest_handshake).map(rfc3339),
            endpoint: stats.as_ref().and_then(|s| s.endpoint.clone()),
            rx_bytes: stats.as_ref().map_or(0, |s| s.rx_bytes),
            tx_bytes: stats.as_ref().map_or(0, |s| s.tx_bytes),
        }
    }
}

impl From<ForeignTunnel> for WireguardNeighbourDto {
    fn from(t: ForeignTunnel) -> Self {
        Self {
            name: t.name,
            image: t.image,
            ports: t.ports,
            running: t.running,
        }
    }
}

impl From<WireguardOverview> for WireguardStatusDto {
    fn from(o: WireguardOverview) -> Self {
        Self {
            tools_installed: o.tools_installed,
            server: o.server.as_ref().map(Into::into),
            running: o.running,
            clients: o.clients.into_iter().map(Into::into).collect(),
            foreign: o.foreign.into_iter().map(Into::into).collect(),
            suggested_port: o.suggested_port,
            suggested_subnet: o.suggested_subnet.to_string(),
            lan: o.lan.iter().map(ToString::to_string).collect(),
        }
    }
}
