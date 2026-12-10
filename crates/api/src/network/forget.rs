use axum::Json;
use axum::extract::{Path, State};
use lar_application::network::Forgotten;
use serde::Serialize;
use ts_rs::TS;

use super::{ChangeDto, NetworkState};
use crate::error::ApiError;

/// Reply of a forget: `pending` when the network was in use and the change
/// waits for confirmation like any other; `null` when it was not in use and
/// its profiles are already gone (no restore point can bring them back).
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ForgetDto {
    pub pending: Option<ChangeDto>,
}

/// `DELETE /api/v1/network/wifi/networks/{ssid}`.
pub async fn handle(
    State(state): State<NetworkState>,
    Path(ssid): Path<String>,
) -> Result<Json<ForgetDto>, ApiError> {
    let uc = state.forget;
    // Own task, like `detached`: the change must finish even if the client goes away.
    let forgotten = tokio::spawn(async move { uc.execute(&ssid).await })
        .await
        .map_err(|e| lar_domain::DomainError::external("network change task", e))??;
    Ok(Json(ForgetDto {
        pending: match forgotten {
            Forgotten::Now => None,
            Forgotten::Pending(p) => Some(p.into()),
        },
    }))
}
