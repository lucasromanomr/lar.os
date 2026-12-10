use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::DomainError;
use lar_domain::power::{DeviceName, MacAddress, NewWolDevice};
use serde::Deserialize;
use ts_rs::TS;

use super::{PowerState, WolDeviceDto};
use crate::error::ApiError;

/// Body of `POST /api/v1/power/wol/devices`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewWolDeviceDto {
    /// 1 to 64 characters.
    pub name: String,
    /// Six hex pairs, separated by `:` or `-`, or not at all.
    pub mac: String,
}

/// `POST /api/v1/power/wol/devices`: `201` with the saved device, `409` for a known MAC.
pub async fn handle(
    State(state): State<PowerState>,
    Json(dto): Json<NewWolDeviceDto>,
) -> Result<(StatusCode, Json<WolDeviceDto>), ApiError> {
    let device = NewWolDevice {
        name: DeviceName::parse(&dto.name)?,
        mac: MacAddress::parse(&dto.mac)?,
    };
    let add = state.add_device;
    let saved = tokio::spawn(async move { add.execute(device).await })
        .await
        .map_err(|e| DomainError::external("wake-on-lan device add", e))??;
    Ok((StatusCode::CREATED, Json(saved.into())))
}
