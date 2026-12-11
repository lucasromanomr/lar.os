use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_application::backups::RestoreTarget;
use lar_domain::backups::{PlanId, SnapshotId};
use serde::Deserialize;
use ts_rs::TS;

use super::{BackupsState, RestoreDto, detached};
use crate::error::ApiError;

/// Where a snapshot goes back to.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RestoreToDto {
    /// An app's copy, back in place (the current data is kept aside).
    App,
    /// Any copy, into a new folder under `Restored/`.
    Folder,
}

/// Body of `POST /api/v1/backups/plans/{id}/snapshots/{snapshot}/restore`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RestoreInputDto {
    pub to: RestoreToDto,
}

/// `POST .../snapshots/{snapshot}/restore`: `202`; the outcome shows in `GET /api/v1/backups`.
pub async fn handle(
    State(state): State<BackupsState>,
    Path((id, snapshot)): Path<(i64, String)>,
    Json(dto): Json<RestoreInputDto>,
) -> Result<(StatusCode, Json<RestoreDto>), ApiError> {
    let snapshot = SnapshotId::parse(&snapshot)?;
    let to = match dto.to {
        RestoreToDto::App => RestoreTarget::App,
        RestoreToDto::Folder => RestoreTarget::Folder,
    };
    let restore = state.restore;
    let status = detached("restore start", async move {
        restore.execute(PlanId(id), snapshot, to).await
    })
    .await?;
    Ok((StatusCode::ACCEPTED, Json(status.into())))
}
