use axum::Json;
use axum::extract::{Query, State};
use lar_domain::files::{FileIdentity, RelativePath};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::FilesState;
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
pub struct IdentifyQuery {
    path: String,
}

/// What a file holds, told by its first bytes.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FileIdentityDto {
    /// `image`, `video`, `audio`, `archive`, `document`, `font`, `application`, `text` or `unknown`.
    pub kind: String,
    pub mime: String,
    /// The usual extension for this content (`png`), `null` when unknown.
    pub extension: Option<String>,
}

impl From<FileIdentity> for FileIdentityDto {
    fn from(identity: FileIdentity) -> Self {
        Self {
            kind: identity.kind.as_str().to_owned(),
            mime: identity.mime,
            extension: identity.extension,
        }
    }
}

/// `GET /api/v1/files/identify?path=<file>`: the content type of a file, for "Open With".
pub async fn handle(
    State(state): State<FilesState>,
    Query(q): Query<IdentifyQuery>,
) -> Result<Json<FileIdentityDto>, ApiError> {
    let path = RelativePath::parse(&q.path)?;
    Ok(Json(state.identify.execute(&path).await?.into()))
}
