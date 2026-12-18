//! Stream an encrypted repository to the browser without buffering the complete archive.

use super::BackupsState;
use crate::error::ApiError;
use axum::{
    body::Body,
    extract::{Path, State},
    http::header,
    response::IntoResponse,
};
use lar_domain::backups::{PlanId, SnapshotId};

/// Download a copy from the selected plan. The attachment name contains only a validated ID.
pub async fn handle(
    State(state): State<BackupsState>,
    Path((plan, id)): Path<(i64, String)>,
) -> Result<impl IntoResponse, ApiError> {
    let id = SnapshotId::parse(&id)?;
    let file = state.export.download(PlanId(plan), &id).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/x-tar".to_owned()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"lar-backup-{id}.tar\""),
            ),
            (header::CACHE_CONTROL, "private, no-store".to_owned()),
            (header::CONTENT_LENGTH, file.size.to_string()),
        ],
        Body::from_stream(file.body),
    ))
}
