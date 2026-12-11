use axum::Json;
use axum::extract::{Path, State};
use axum::http::header::CACHE_CONTROL;
use axum::response::IntoResponse;
use lar_domain::wireguard::WgClientId;
use serde::Serialize;
use ts_rs::TS;

use super::WireguardState;
use crate::error::ApiError;

/// A device's configuration: the screen draws its QR code and saves the file.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WireguardClientConfigDto {
    /// `iPhone-do-Lucas.conf`: only `[A-Za-z0-9_=+.-]`, at most 15 before `.conf`,
    /// so the WireGuard apps take it as the tunnel's name.
    pub file_name: String,
    /// The `.conf` text, with the device's private key.
    pub text: String,
}

/// `GET /api/v1/wireguard/clients/{id}/config`. It holds the device's
/// private key, so it is never cached.
pub async fn handle(
    State(state): State<WireguardState>,
    Path(id): Path<i64>,
) -> Result<impl IntoResponse, ApiError> {
    let file = state.client_file.execute(WgClientId(id)).await?;
    let body = WireguardClientConfigDto {
        file_name: format!("{}.conf", file.stem),
        text: file.text,
    };
    Ok(([(CACHE_CONTROL, "no-store")], Json(body)))
}
