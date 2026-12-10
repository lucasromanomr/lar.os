use axum::Json;
use axum::extract::{Query, State};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{CategoryDto, StoreAppDto, StoreState, rfc3339};

/// Query of `GET /api/v1/store/apps`: free text `q` and a `category` name.
#[derive(Debug, Deserialize)]
pub struct CatalogQuery {
    q: Option<String>,
    category: Option<String>,
}

/// Body of `GET /api/v1/store/apps`. `refreshedAt` is null until the first
/// download; then the list is empty and the UI says so.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CatalogDto {
    pub apps: Vec<StoreAppDto>,
    pub categories: Vec<CategoryDto>,
    /// RFC 3339 UTC.
    pub refreshed_at: Option<String>,
    /// This server's Docker platform name (`arm64` on the Pi).
    pub arch: String,
}

pub async fn handle(State(state): State<StoreState>, Query(q): Query<CatalogQuery>) -> Json<CatalogDto> {
    let category = q.category.as_deref().filter(|c| !c.is_empty());
    let page = state.list.execute(q.q.as_deref().unwrap_or(""), category);
    Json(CatalogDto {
        apps: page
            .apps
            .iter()
            .map(|a| StoreAppDto::new(a, &page.arch))
            .collect(),
        categories: page.categories.into_iter().map(Into::into).collect(),
        refreshed_at: rfc3339(page.refreshed_at),
        arch: page.arch,
    })
}
