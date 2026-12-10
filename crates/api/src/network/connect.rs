use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use ts_rs::TS;

use super::{ChangeDto, NetworkState, detached};
use crate::error::ApiError;

/// Body of `POST /api/v1/network/wifi/connect`.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConnectWifiDto {
    pub ssid: String,
    /// Omit for open networks and for networks already saved.
    #[ts(optional)]
    pub password: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub hidden: Option<bool>,
}

impl std::fmt::Debug for ConnectWifiDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectWifiDto")
            .field("ssid", &self.ssid)
            .field("hidden", &self.hidden)
            .finish_non_exhaustive()
    }
}

/// `POST /api/v1/network/wifi/connect`.
pub async fn handle(
    State(state): State<NetworkState>,
    Json(body): Json<ConnectWifiDto>,
) -> Result<Json<ChangeDto>, ApiError> {
    let uc = state.connect;
    let change = detached(async move {
        uc.execute(&body.ssid, body.password.as_deref(), body.hidden.unwrap_or(false))
            .await
    })
    .await?;
    Ok(Json(change))
}
