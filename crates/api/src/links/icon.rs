use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use lar_domain::links::{IconImage, LinkUrl};
use serde::Deserialize;

use super::{LinksState, icon_of};
use crate::error::ApiError;

/// Query of `GET /api/v1/links/icon-preview`: the link as typed in the edit dialog.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewQuery {
    pub url: String,
    pub icon: Option<String>,
    pub icon_url: Option<String>,
}

/// `GET /api/v1/links/{id}/icon`: the saved link's picture; `404` for a plain tile or when the
/// site has none, `503` when it can't be reached (the interface then draws a plain tile).
pub async fn saved(State(state): State<LinksState>, Path(id): Path<i64>) -> Result<Response, ApiError> {
    Ok(picture(state.icon.execute(id).await?))
}

/// `GET /api/v1/links/icon-preview?url=&icon=&iconUrl=`: the picture a link would show, before saving.
pub async fn preview(
    State(state): State<LinksState>,
    Query(q): Query<PreviewQuery>,
) -> Result<Response, ApiError> {
    let page = LinkUrl::parse(&q.url)?;
    let icon = icon_of(q.icon.as_deref(), q.icon_url.as_deref())?;
    Ok(picture(state.icon.preview(&page, &icon).await?))
}

/// The picture as an image the browser may keep for a day. The type comes from the bytes; the
/// sandbox policy keeps an SVG from running anything if it is ever opened on its own.
fn picture(icon: IconImage) -> Response {
    (
        [
            (header::CONTENT_TYPE, icon.kind.mime()),
            (header::CACHE_CONTROL, "private, max-age=86400"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; style-src 'unsafe-inline'; sandbox",
            ),
        ],
        icon.bytes,
    )
        .into_response()
}
