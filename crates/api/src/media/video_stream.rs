use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use lar_domain::files::RelativePath;
use serde::Deserialize;

use super::MediaState;
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
pub struct StreamQuery {
    path: String,
    /// Whole seconds into the video; seeking asks again with a new start.
    #[serde(default)]
    start: u32,
}

/// `GET /api/v1/media/video/stream?path=<file>&start=<s>`: the video converted to H.264/AAC in
/// fragmented MP4 while it plays. No length and no ranges: it is produced live.
pub async fn handle(
    State(state): State<MediaState>,
    Query(q): Query<StreamQuery>,
) -> Result<Response, ApiError> {
    let path = RelativePath::parse(&q.path)?;
    let body = state.stream_video.execute(&path, q.start).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "video/mp4"),
            (header::CACHE_CONTROL, "no-store"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        Body::from_stream(body),
    )
        .into_response())
}
