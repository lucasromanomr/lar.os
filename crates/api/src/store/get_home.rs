use axum::Json;
use axum::extract::{Query, State};
use serde::Serialize;
use ts_rs::TS;

use super::{LangQuery, StoreAppSummaryDto, StoreCategoryDto, StoreState, rfc3339};
use crate::error::ApiError;

/// Wire format of `GET /api/v1/store`: the store's front page.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoreHomeDto {
    pub featured: Vec<StoreAppSummaryDto>,
    pub recommended: Vec<StoreAppSummaryDto>,
    /// The apps the catalogs changed last, newest first.
    pub recently_updated: Vec<StoreAppSummaryDto>,
    pub categories: Vec<StoreCategoryDto>,
    /// Apps this server can install.
    pub app_count: u32,
    /// RFC 3339; `null` while no catalog was ever downloaded.
    pub fetched_at: Option<String>,
}

pub async fn handle(
    State(state): State<StoreState>,
    Query(q): Query<LangQuery>,
) -> Result<Json<StoreHomeDto>, ApiError> {
    let lang = q.language()?;
    let home = state.home.execute().await?;
    Ok(Json(StoreHomeDto {
        featured: home
            .featured
            .iter()
            .map(|a| StoreAppSummaryDto::new(a, true, a.asks_for_system_access(), lang))
            .collect(),
        recommended: home
            .recommended
            .iter()
            .map(|a| StoreAppSummaryDto::new(a, true, a.asks_for_system_access(), lang))
            .collect(),
        recently_updated: home
            .recently_updated
            .iter()
            .map(|a| StoreAppSummaryDto::new(a, true, a.asks_for_system_access(), lang))
            .collect(),
        categories: home.categories.into_iter().map(Into::into).collect(),
        app_count: u32::try_from(home.app_count).unwrap_or(u32::MAX),
        fetched_at: home.fetched_at.map(rfc3339),
    }))
}
