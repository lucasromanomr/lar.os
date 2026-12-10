use axum::Json;
use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use futures_util::TryStreamExt;
use lar_domain::files::{ByteStream, FileName, RelativePath};
use serde::Deserialize;

use super::{EntryDto, FilesState, flag};
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
pub struct UploadQuery {
    #[serde(default)]
    dir: String,
    name: String,
    overwrite: Option<String>,
}

/// `POST /api/v1/files/upload?dir=<dir>&name=<name>[&overwrite=1]`; the body is the raw file.
pub async fn handle(
    State(state): State<FilesState>,
    Query(q): Query<UploadQuery>,
    body: Body,
) -> Result<(StatusCode, Json<EntryDto>), ApiError> {
    let dir = RelativePath::parse(&q.dir)?;
    let name = FileName::parse(&q.name)?;
    let stream = ByteStream::new(body.into_data_stream().map_err(std::io::Error::other));
    let entry = state
        .upload
        .execute(&dir, &name, flag(q.overwrite.as_deref()), stream)
        .await?;
    Ok((StatusCode::CREATED, Json(entry.into())))
}
