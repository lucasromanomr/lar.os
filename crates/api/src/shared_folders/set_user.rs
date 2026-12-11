use axum::Json;
use axum::extract::{Path, State};
use lar_domain::files::RelativePath;
use lar_domain::shared_folders::NewFolderGrant;

use super::{SetSharedFoldersRequest, SharedFolderDto, SharedFoldersState};
use crate::error::ApiError;

/// `PUT /api/v1/shared-folders/users/{id}`: replaces the folders shared with that account
/// and answers with the stored list.
pub async fn handle(
    State(state): State<SharedFoldersState>,
    Path(id): Path<i64>,
    Json(body): Json<SetSharedFoldersRequest>,
) -> Result<Json<Vec<SharedFolderDto>>, ApiError> {
    let grants = body
        .folders
        .iter()
        .map(|f| {
            Ok(NewFolderGrant {
                path: RelativePath::parse(&f.path)?,
                writable: f.writable,
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    let stored = state.set.execute(id, &grants).await?;
    Ok(Json(
        stored
            .into_iter()
            .map(|g| SharedFolderDto::new(g, true))
            .collect(),
    ))
}
