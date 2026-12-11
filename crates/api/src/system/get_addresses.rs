//! `GET /api/v1/system/addresses`: the names and IPs of this server, so the UI can open saved
//! addresses of this server through whatever address the browser is using.

use axum::Json;
use axum::extract::State;
use lar_domain::system::ServerAddresses;
use serde::Serialize;
use ts_rs::TS;

use super::SystemState;
use crate::error::ApiError;

/// Wire format of `GET /api/v1/system/addresses`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServerAddressesDto {
    /// The kernel's host name, as is.
    pub hostname: String,
    /// Lower-case names: host name, `<hostname>.local` and the Tailscale MagicDNS name when connected.
    pub names: Vec<String>,
    /// Every interface address (IPv4 and IPv6, Tailscale included), never loopback; IPv6 without brackets.
    pub ips: Vec<String>,
}

impl From<ServerAddresses> for ServerAddressesDto {
    fn from(a: ServerAddresses) -> Self {
        Self {
            hostname: a.hostname,
            names: a.names,
            ips: a.ips.iter().map(ToString::to_string).collect(),
        }
    }
}

pub async fn handle(State(state): State<SystemState>) -> Result<Json<ServerAddressesDto>, ApiError> {
    Ok(Json(state.get_addresses.execute().await?.into()))
}
