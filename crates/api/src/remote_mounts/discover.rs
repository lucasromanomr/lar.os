use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{RemoteMountsState, ShareKindDto};
use crate::error::ApiError;

/// Body of `POST /api/v1/remote-mounts/discover`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiscoverSharesRequest {
    pub host: String,
    pub kind: ShareKindDto,
}

/// Shares (SMB, anonymous listing) or exports (NFS) a host offers.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiscoveredSharesDto {
    pub shares: Vec<String>,
}

/// `503` when `smbclient` / `showmount` is missing; `400` when the host
/// cannot be listed (with the tool's reason).
pub async fn handle(
    State(state): State<RemoteMountsState>,
    Json(req): Json<DiscoverSharesRequest>,
) -> Result<Json<DiscoveredSharesDto>, ApiError> {
    let shares = state.discover.execute(req.kind.into(), &req.host).await?;
    Ok(Json(DiscoveredSharesDto { shares }))
}
