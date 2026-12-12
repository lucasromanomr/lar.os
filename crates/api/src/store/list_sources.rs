//! Public source metadata for the built-in selection and downloadable stores.

use axum::Json;
use axum::extract::State;
use lar_application::store::SourceSummary;
use lar_domain::store::LAROS_STORE;
use serde::Serialize;
use ts_rs::TS;

use super::StoreState;
use crate::error::ApiError;

/// One place the store reads apps from.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoreSourceDto {
    /// Source identifier. The built-in selection uses `laros.local`.
    pub id: String,
    pub name: String,
    /// Archive URL, empty for the bundled selection.
    pub url: String,
    /// Catalog format, including `bundled` for the read-only selection.
    pub kind: String,
    pub enabled: bool,
    /// Built-in sources cannot be removed. Only downloadable stores can be turned off.
    pub builtin: bool,
    /// Apps it adds to the store now (0 when off or never read).
    pub app_count: u32,
}

impl From<&SourceSummary> for StoreSourceDto {
    fn from(s: &SourceSummary) -> Self {
        Self {
            id: s.source.id.to_string(),
            name: s.source.name.clone(),
            url: s.source.url.as_str().to_owned(),
            kind: s.source.kind.as_str().to_owned(),
            enabled: s.source.enabled,
            builtin: s.source.builtin,
            app_count: u32::try_from(s.app_count).unwrap_or(u32::MAX),
        }
    }
}

/// `GET /api/v1/store/sources`: the LarOS selection first, then downloadable stores.
pub async fn handle(State(state): State<StoreState>) -> Result<Json<Vec<StoreSourceDto>>, ApiError> {
    let list = state.list_sources.execute().await?;
    let mut sources = Vec::with_capacity(list.sources.len() + 1);
    if list.bundled_count > 0 {
        sources.push(StoreSourceDto {
            id: LAROS_STORE.into(),
            name: "LarOS".into(),
            url: String::new(),
            kind: "bundled".into(),
            enabled: true,
            builtin: true,
            app_count: u32::try_from(list.bundled_count).unwrap_or(u32::MAX),
        });
    }
    sources.extend(list.sources.iter().map(StoreSourceDto::from));
    Ok(Json(sources))
}
