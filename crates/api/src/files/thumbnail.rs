use axum::extract::{Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use lar_domain::files::RelativePath;
use serde::Deserialize;

use super::FilesState;
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
pub struct ThumbnailQuery {
    path: String,
}

/// `GET /api/v1/files/thumbnail?path=<file>`: PNG of a PDF's first page or JPEG of a photo or video
/// frame, cached by the browser for a day.
pub async fn handle(
    State(state): State<FilesState>,
    Query(q): Query<ThumbnailQuery>,
) -> Result<Response, ApiError> {
    let path = RelativePath::parse(&q.path)?;
    let thumbnail = state.thumbnail.execute(&path).await?;
    Ok((
        [
            (header::CONTENT_TYPE, thumbnail.mime),
            // The URL does not change when the file does; a day is the trade-off for a Pi.
            (header::CACHE_CONTROL, "private, max-age=86400"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        thumbnail.bytes,
    )
        .into_response())
}
