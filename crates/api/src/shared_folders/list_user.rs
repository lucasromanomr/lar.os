use axum::Json;
use axum::extract::{Path, State};

use super::{SharedFolderDto, SharedFoldersState};
use crate::error::ApiError;

/// `GET /api/v1/shared-folders/users/{id}`: the folders shared with that account.
pub async fn handle(
    State(state): State<SharedFoldersState>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<SharedFolderDto>>, ApiError> {
    let grants = state.list.execute(id).await?;
    Ok(Json(
        grants
            .into_iter()
            .map(|g| SharedFolderDto::new(g, true))
            .collect(),
    ))
}
