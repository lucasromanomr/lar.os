use axum::extract::State;
use axum::{Extension, Json};
use lar_domain::auth::User;

use super::{SharedFolderDto, SharedFoldersState};
use crate::error::ApiError;

/// `GET /api/v1/account/shared-folders`: the folders shared with the signed-in member,
/// without their place on the server. Administrators get an empty list: they see everything.
pub async fn handle(
    State(state): State<SharedFoldersState>,
    Extension(user): Extension<User>,
) -> Result<Json<Vec<SharedFolderDto>>, ApiError> {
    if user.role.is_admin() {
        return Ok(Json(Vec::new()));
    }
    let grants = state.list.execute(user.id).await?;
    Ok(Json(
        grants
            .into_iter()
            .map(|g| SharedFolderDto::new(g, false))
            .collect(),
    ))
}
