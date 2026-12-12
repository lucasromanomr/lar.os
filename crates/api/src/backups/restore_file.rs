//! Recover only the selected file and return the path to the new copy.

use axum::Json;
use axum::extract::{Path, State};
use lar_domain::backups::{PlanId, SnapshotId};
use lar_domain::files::RelativePath;

use super::{BackupsState, FileVersionInputDto, detached};
use crate::error::ApiError;

/// POST /plans/{id}/snapshots/{snapshot}/file. Keep the repository reserved
/// until the operation finishes even if the client disconnects.
pub async fn handle(
    State(state): State<BackupsState>,
    Path((id, snapshot)): Path<(i64, String)>,
    Json(input): Json<FileVersionInputDto>,
) -> Result<Json<String>, ApiError> {
    let path = RelativePath::parse(&input.path)?;
    let snapshot = SnapshotId::parse(&snapshot)?;
    let restored = detached("restore one file", async move {
        state.versions.restore(PlanId(id), &snapshot, &path).await
    })
    .await?;
    Ok(Json(restored.to_string()))
}
