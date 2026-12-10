use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use lar_domain::files::RelativePath;
use serde::Deserialize;

use super::{ShareLinksState, grant_cookie};
use crate::error::ApiError;
use crate::files::download::{requested_range, respond};

#[derive(Debug, Deserialize)]
pub struct DownloadQuery {
    #[serde(default)]
    path: String,
}

/// `GET /api/public/share/{token}/download[?path=<file in folder>]`, streamed,
/// always as an attachment, with single `Range` support.
pub async fn handle(
    State(state): State<ShareLinksState>,
    Path(token): Path<String>,
    Query(q): Query<DownloadQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let inner = RelativePath::parse(&q.path)?;
    let grant = grant_cookie::read(&headers);
    let download = state
        .download
        .execute(&token, grant.as_ref(), &inner, requested_range(&headers))
        .await?;
    respond(download, "attachment")
}
