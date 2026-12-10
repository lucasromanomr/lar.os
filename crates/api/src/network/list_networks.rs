use axum::Json;
use axum::extract::State;
use lar_domain::network::{WifiBand, WifiNetwork, WifiSecurity};
use serde::Serialize;
use ts_rs::TS;

use super::NetworkState;
use crate::error::ApiError;

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WifiSecurityDto {
    Open,
    Wep,
    WpaPersonal,
    Wpa3Personal,
    Enterprise,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub enum WifiBandDto {
    #[serde(rename = "2.4GHz")]
    Ghz2_4,
    #[serde(rename = "5GHz")]
    Ghz5,
    #[serde(rename = "6GHz")]
    Ghz6,
    #[serde(rename = "other")]
    Other,
}

/// One network in `GET /api/v1/network/wifi/networks`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WifiNetworkDto {
    /// Bytes that are not UTF-8 show as `�`.
    pub ssid: String,
    pub signal_percent: u8,
    pub security: WifiSecurityDto,
    pub frequency_mhz: u32,
    pub band: WifiBandDto,
    pub known: bool,
    pub in_use: bool,
}

impl From<WifiNetwork> for WifiNetworkDto {
    fn from(n: WifiNetwork) -> Self {
        Self {
            ssid: n.ssid.to_display(),
            signal_percent: n.signal_percent,
            security: match n.security {
                WifiSecurity::Open => WifiSecurityDto::Open,
                WifiSecurity::Wep => WifiSecurityDto::Wep,
                WifiSecurity::WpaPersonal => WifiSecurityDto::WpaPersonal,
                WifiSecurity::Wpa3Personal => WifiSecurityDto::Wpa3Personal,
                WifiSecurity::Enterprise => WifiSecurityDto::Enterprise,
            },
            frequency_mhz: n.frequency_mhz,
            band: match n.band {
                WifiBand::Ghz2_4 => WifiBandDto::Ghz2_4,
                WifiBand::Ghz5 => WifiBandDto::Ghz5,
                WifiBand::Ghz6 => WifiBandDto::Ghz6,
                WifiBand::Other => WifiBandDto::Other,
            },
            known: n.known,
            in_use: n.in_use,
        }
    }
}

/// `GET /api/v1/network/wifi/networks`.
pub async fn handle(State(state): State<NetworkState>) -> Result<Json<Vec<WifiNetworkDto>>, ApiError> {
    let list = state.list_networks.execute().await?;
    Ok(Json(list.into_iter().map(Into::into).collect()))
}
