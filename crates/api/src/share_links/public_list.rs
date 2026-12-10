use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use lar_domain::files::RelativePath;
use serde::Deserialize;

use super::{ShareLinksState, grant_cookie};
use crate::error::ApiError;
use crate::files::ListingDto;

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    path: String,
}

/// `GET /api/public/share/{token}/list?path=<sub>`: a folder inside a shared folder.
/// Paths are relative to the shared folder.
pub async fn handle(
    State(state): State<ShareLinksState>,
    Path(token): Path<String>,
    Query(q): Query<ListQuery>,
    headers: HeaderMap,
) -> Result<Json<ListingDto>, ApiError> {
    let inner = RelativePath::parse(&q.path)?;
    let grant = grant_cookie::read(&headers);
    let entries = state.list_folder.execute(&token, grant.as_ref(), &inner).await?;
    Ok(Json(ListingDto {
        path: inner.to_string(),
        entries: entries.into_iter().map(Into::into).collect(),
    }))
}
