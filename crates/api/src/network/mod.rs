mod confirm;
mod connect;
mod disconnect;
mod dns;
mod forget;
mod get_status;
mod list_networks;
mod scan;
mod set_primary;
mod set_wifi_enabled;

use axum::Router;
use axum::routing::{delete, get, post, put};
use lar_application::network::{
    ConfirmChange, ConnectWifi, DisconnectWifi, ForgetWifi, GetNetworkStatus, ListWifiNetworks, ScanWifi,
    SetPrimaryLink, SetWifiEnabled,
};
use lar_domain::DomainError;
use lar_domain::network::{ChangeKind, PendingChange};
use serde::Serialize;
use ts_rs::TS;

use crate::error::ApiError;

pub use dns::{DnsDto, DnsInputDto, DnsProviderDto, DnsState, dns_routes};
pub use forget::ForgetDto;
pub use get_status::{InterfaceKindDto, LinkStateDto, NetworkInterfaceDto, NetworkStatusDto, PendingInfoDto};
pub use list_networks::{WifiBandDto, WifiNetworkDto, WifiSecurityDto};

/// Request extension set by the server's listeners: the server's own address
/// the client connected to. Turning Wi-Fi off is refused when it belongs to
/// Wi-Fi, since the browser would lose the server with it.
#[derive(Debug, Clone, Copy)]
pub struct ServerAddr(pub std::net::SocketAddr);

/// Use cases of the network feature.
#[derive(Debug, Clone)]
pub struct NetworkState {
    pub status: GetNetworkStatus,
    pub scan: ScanWifi,
    pub list_networks: ListWifiNetworks,
    pub connect: ConnectWifi,
    pub disconnect: DisconnectWifi,
    pub forget: ForgetWifi,
    pub set_wifi_enabled: SetWifiEnabled,
    pub set_primary: SetPrimaryLink,
    pub confirm: ConfirmChange,
}

/// Routes under `/api/v1/network`.
pub fn routes(state: NetworkState) -> Router {
    Router::new()
        .route("/status", get(get_status::handle))
        .route("/wifi/scan", post(scan::handle))
        .route("/wifi/networks", get(list_networks::handle))
        .route("/wifi/networks/{ssid}", delete(forget::handle))
        .route("/wifi/connect", post(connect::handle))
        .route("/wifi/disconnect", post(disconnect::handle))
        .route("/wifi/enabled", put(set_wifi_enabled::handle))
        .route("/primary", put(set_primary::handle))
        .route("/confirm", post(confirm::handle))
        .with_state(state)
}

/// Reply to every change: confirm with `token` within `expiresInSeconds`, or it is undone.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChangeDto {
    pub token: String,
    #[ts(type = "number")]
    pub expires_in_seconds: u64,
}

impl From<PendingChange> for ChangeDto {
    fn from(p: PendingChange) -> Self {
        Self {
            token: p.token.to_hex(),
            expires_in_seconds: p.expires_in.as_secs(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChangeKindDto {
    ConnectWifi,
    DisconnectWifi,
    ForgetWifi,
    WifiOn,
    WifiOff,
    SetPrimary,
}

impl From<ChangeKind> for ChangeKindDto {
    fn from(k: ChangeKind) -> Self {
        match k {
            ChangeKind::ConnectWifi => Self::ConnectWifi,
            ChangeKind::DisconnectWifi => Self::DisconnectWifi,
            ChangeKind::ForgetWifi => Self::ForgetWifi,
            ChangeKind::WifiOn => Self::WifiOn,
            ChangeKind::WifiOff => Self::WifiOff,
            ChangeKind::SetPrimary => Self::SetPrimary,
        }
    }
}

/// Runs a network change on its own task, so it finishes even if the client's
/// connection drops halfway (the change itself may be what drops it). A lost
/// reply means nobody confirms, and NetworkManager rolls back: the safe outcome.
async fn detached<F>(change: F) -> Result<ChangeDto, ApiError>
where
    F: Future<Output = Result<PendingChange, DomainError>> + Send + 'static,
{
    let pending = tokio::spawn(change)
        .await
        .map_err(|e| DomainError::external("network change task", e))??;
    Ok(pending.into())
}
