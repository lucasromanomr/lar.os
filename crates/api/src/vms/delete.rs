use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde::Deserialize;

use super::{VmsState, name};
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteQuery {
    #[serde(default)]
    keep_disks: bool,
}

/// `DELETE /api/v1/vms/{name}?keepDisks=true`: 409 `vm_running` while it runs.
pub async fn handle(
    State(state): State<VmsState>,
    Path(raw): Path<String>,
    Query(query): Query<DeleteQuery>,
) -> Result<StatusCode, ApiError> {
    state.delete.execute(&name(&raw)?, query.keep_disks).await?;
    Ok(StatusCode::NO_CONTENT)
}
