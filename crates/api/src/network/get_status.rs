use axum::Json;
use axum::extract::State;
use lar_application::network::NetworkStatus;
use lar_domain::network::{InterfaceKind, LinkState, NetworkInterface, PrimaryLink};
use serde::Serialize;
use ts_rs::TS;

use super::{ChangeKindDto, NetworkState};
use crate::error::ApiError;

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum InterfaceKindDto {
    Ethernet,
    Wifi,
    Other,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LinkStateDto {
    Connected,
    Connecting,
    Disconnected,
    Unavailable,
    Unmanaged,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NetworkInterfaceDto {
    pub name: String,
    pub kind: InterfaceKindDto,
    pub state: LinkStateDto,
    pub mac: Option<String>,
    /// With prefix, e.g. `192.168.8.181/24`.
    pub ipv4: Vec<String>,
    pub ipv6: Vec<String>,
    pub gateway: Option<String>,
    pub connection: Option<String>,
    pub is_primary: bool,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PendingInfoDto {
    pub kind: ChangeKindDto,
    #[ts(type = "number")]
    pub expires_in_seconds: u64,
}

/// Wire format of `GET /api/v1/network/status`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NetworkStatusDto {
    pub interfaces: Vec<NetworkInterfaceDto>,
    pub wifi_enabled: bool,
    /// The saved primary-link choice; `null` = automatic.
    pub primary: Option<String>,
    pub pending: Option<PendingInfoDto>,
}

impl From<NetworkInterface> for NetworkInterfaceDto {
    fn from(i: NetworkInterface) -> Self {
        Self {
            name: i.name.to_string(),
            kind: match i.kind {
                InterfaceKind::Ethernet => InterfaceKindDto::Ethernet,
                InterfaceKind::Wifi => InterfaceKindDto::Wifi,
                InterfaceKind::Other => InterfaceKindDto::Other,
            },
            state: match i.state {
                LinkState::Connected => LinkStateDto::Connected,
                LinkState::Connecting => LinkStateDto::Connecting,
                LinkState::Disconnected => LinkStateDto::Disconnected,
                LinkState::Unavailable => LinkStateDto::Unavailable,
                LinkState::Unmanaged => LinkStateDto::Unmanaged,
            },
            mac: i.mac,
            ipv4: i.ipv4,
            ipv6: i.ipv6,
            gateway: i.gateway,
            connection: i.connection,
            is_primary: i.is_primary,
        }
    }
}

impl From<NetworkStatus> for NetworkStatusDto {
    fn from(s: NetworkStatus) -> Self {
        Self {
            interfaces: s.snapshot.interfaces.into_iter().map(Into::into).collect(),
            wifi_enabled: s.snapshot.wifi_enabled,
            primary: match s.primary {
                PrimaryLink::Automatic => None,
                PrimaryLink::Interface(name) => Some(name.to_string()),
            },
            pending: s.pending.map(|(kind, left)| PendingInfoDto {
                kind: kind.into(),
                // Rounded up, so a change with time left never shows 0.
                expires_in_seconds: left.as_secs() + u64::from(left.subsec_nanos() > 0),
            }),
        }
    }
}

/// `GET /api/v1/network/status`.
pub async fn handle(State(state): State<NetworkState>) -> Result<Json<NetworkStatusDto>, ApiError> {
    Ok(Json(state.status.execute().await?.into()))
}
