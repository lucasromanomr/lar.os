use axum::Json;
use axum::body::Body;
use axum::extract::{Path, Query, State};
use futures_util::TryStreamExt;
use lar_application::files::UploadProgress;
use lar_domain::files::{ByteStream, UploadId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::ApiError;
use crate::files::{EntryDto, FilesState};

#[derive(Debug, Deserialize)]
pub struct AppendQuery {
    offset: u64,
}

/// Answer to a part: the new offset, and the saved file once the last byte arrived.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppendUploadDto {
    #[ts(type = "number")]
    pub received: u64,
    pub entry: Option<EntryDto>,
}

/// `PATCH /api/v1/files/uploads/{id}?offset=<n>`; the body is the next bytes of the file.
pub async fn handle(
    State(state): State<FilesState>,
    Path(id): Path<String>,
    Query(q): Query<AppendQuery>,
    body: Body,
) -> Result<Json<AppendUploadDto>, ApiError> {
    let id = UploadId::parse(&id)?;
    let stream = ByteStream::new(body.into_data_stream().map_err(std::io::Error::other));
    let dto = match state.append_upload.execute(&id, q.offset, stream).await? {
        UploadProgress::Partial(session) => AppendUploadDto {
            received: session.received,
            entry: None,
        },
        UploadProgress::Done(entry) => AppendUploadDto {
            received: entry.size_bytes,
            entry: Some(entry.into()),
        },
    };
    Ok(Json(dto))
}
