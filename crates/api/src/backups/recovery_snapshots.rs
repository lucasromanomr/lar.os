//! Lists existing backup copies without opening a writable plan.

use axum::Json;
use axum::extract::State;

use super::{BackupsState, RecoveryRepositoryDto, SnapshotDto};
use crate::error::ApiError;

/// `POST /api/v1/backups/recovery/snapshots`: inspect an existing repository.
pub(super) async fn handle(
    State(state): State<BackupsState>,
    Json(dto): Json<RecoveryRepositoryDto>,
) -> Result<Json<Vec<SnapshotDto>>, ApiError> {
    let snapshots = state.snapshots.recover(&dto.parse()?).await?;
    Ok(Json(snapshots.into_iter().map(SnapshotDto::from).collect()))
}
