use std::net::SocketAddr;

use axum::extract::{ConnectInfo, State};
use axum::{Extension, Json};
use lar_domain::network::RequestOrigin;
use serde::Deserialize;
use ts_rs::TS;

use super::{ChangeDto, NetworkState, ServerAddr, detached};
use crate::error::ApiError;

/// Body of `PUT /api/v1/network/wifi/enabled`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WifiEnabledDto {
    pub enabled: bool,
}

/// `PUT /api/v1/network/wifi/enabled`. The connection's two ends tell the use
/// case whether this very request travels over Wi-Fi.
pub async fn handle(
    State(state): State<NetworkState>,
    server: Option<Extension<ServerAddr>>,
    client: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(body): Json<WifiEnabledDto>,
) -> Result<Json<ChangeDto>, ApiError> {
    let origin = RequestOrigin {
        server: server.map(|Extension(ServerAddr(a))| a.ip()),
        client: client.map(|Extension(ConnectInfo(a))| a.ip()),
    };
    let uc = state.set_wifi_enabled;
    Ok(Json(
        detached(async move { uc.execute(body.enabled, origin).await }).await?,
    ))
}
