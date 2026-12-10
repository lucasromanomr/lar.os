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

/// `GET /api/v1/files/thumbnail?path=<file.pdf>`: PNG of the first page, cached by the browser for a day.
pub async fn handle(
    State(state): State<FilesState>,
    Query(q): Query<ThumbnailQuery>,
) -> Result<Response, ApiError> {
    let path = RelativePath::parse(&q.path)?;
    let png = state.thumbnail.execute(&path).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/png"),
            // The URL does not change when the file does; a day is the trade-off for a Pi.
            (header::CACHE_CONTROL, "private, max-age=86400"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        png,
    )
        .into_response())
}
