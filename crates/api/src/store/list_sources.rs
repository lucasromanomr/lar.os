use axum::Json;
use axum::extract::State;
use lar_application::store::SourceSummary;
use serde::Serialize;
use ts_rs::TS;

use super::StoreState;
use crate::error::ApiError;

/// One place the store reads apps from.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoreSourceDto {
    /// Short name, also the id prefix of the source's apps (`bigbear-jellyfin`).
    pub id: String,
    pub name: String,
    /// Address of the archive (`.zip` or `.tar.gz`).
    pub url: String,
    /// Layout of the archive: `casaos`.
    pub kind: String,
    pub enabled: bool,
    /// The store LarOS ships with: it can be turned off but not removed.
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

/// `GET /api/v1/store/sources`: the built-in source first, then the added ones.
pub async fn handle(State(state): State<StoreState>) -> Result<Json<Vec<StoreSourceDto>>, ApiError> {
    let list = state.list_sources.execute().await?;
    Ok(Json(list.iter().map(Into::into).collect()))
}
