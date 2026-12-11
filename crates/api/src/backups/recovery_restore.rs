//! Starts recovery of one snapshot from an existing backup repository.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::backups::SnapshotId;

use super::{BackupsState, RecoveryRepositoryDto, RestoreDto, detached};
use crate::error::ApiError;

/// `POST /api/v1/backups/recovery/snapshots/{snapshot}/restore`: restore to a safe location.
pub(super) async fn handle(
    State(state): State<BackupsState>,
    Path(snapshot): Path<String>,
    Json(dto): Json<RecoveryRepositoryDto>,
) -> Result<(StatusCode, Json<RestoreDto>), ApiError> {
    let snapshot = SnapshotId::parse(&snapshot)?;
    let repo = dto.parse()?;
    let restore = state.restore;
    let status = detached(
        "backup recovery",
        async move { restore.recover(repo, snapshot).await },
    )
    .await?;
    Ok((StatusCode::ACCEPTED, Json(status.into())))
}
