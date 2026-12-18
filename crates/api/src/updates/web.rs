//! Manual web update or restore. The client never supplies a package location.

use axum::{
    Json,
    extract::{Path, State},
};
use lar_domain::DomainError;

use super::UpdatesState;
use crate::error::ApiError;

/// Keeps the install reservation until the filesystem work finishes even if the tab closes.
pub async fn handle(
    State(state): State<UpdatesState>,
    Path(value): Path<String>,
) -> Result<Json<u32>, ApiError> {
    let revision = value
        .parse::<u32>()
        .ok()
        .filter(|n| n.to_string() == value)
        .ok_or_else(|| DomainError::Invalid("invalid web revision".into()))?;
    tokio::spawn(async move { state.web.execute(revision).await })
        .await
        .map_err(|e| DomainError::external("web update", e))??;
    Ok(Json(revision))
}
