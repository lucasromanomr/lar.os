//! Copy one encrypted backup to an existing Google Drive account.

use super::BackupsState;
use crate::error::ApiError;
use axum::{
    Json,
    extract::{Path, State},
};
use lar_domain::backups::{PlanId, SnapshotId};

/// Sends only the chosen snapshot and returns its remote file name after completion.
pub async fn handle(
    State(state): State<BackupsState>,
    Path((plan, id, drive)): Path<(i64, String, i64)>,
) -> Result<Json<String>, ApiError> {
    let id = SnapshotId::parse(&id)?;
    Ok(Json(state.export.upload(PlanId(plan), &id, drive).await?))
}
