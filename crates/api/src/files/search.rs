use std::time::SystemTime;

use axum::Json;
use axum::extract::{Query, State};
use lar_domain::DomainError;
use lar_domain::files::{RelativePath, SearchKind, SearchQuery};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{EntryDto, FilesState};
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchParams {
    #[serde(default)]
    path: String,
    q: String,
    kind: Option<String>,
    min_bytes: Option<u64>,
    within_days: Option<u32>,
}

/// Wire format of `GET /api/v1/files/search`: matches nearest first, and whether a limit cut it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SearchResultDto {
    pub entries: Vec<EntryDto>,
    /// The walk stopped early (500 results, too many items or too long); refine the search.
    pub truncated: bool,
}

/// `GET /api/v1/files/search?path=<dir>&q=<text>[&kind=image][&minBytes=N][&withinDays=N]`.
pub async fn handle(
    State(state): State<FilesState>,
    Query(p): Query<SearchParams>,
) -> Result<Json<SearchResultDto>, ApiError> {
    let dir = RelativePath::parse(&p.path)?;
    let kind = match p.kind.as_deref() {
        None | Some("") => None,
        Some(raw) => {
            Some(SearchKind::parse(raw).ok_or_else(|| DomainError::Invalid(format!("unknown kind {raw}")))?)
        }
    };
    let query = SearchQuery::new(dir, &p.q, kind, p.min_bytes, p.within_days, SystemTime::now())?;
    let result = state.search.execute(&query).await?;
    Ok(Json(SearchResultDto {
        entries: result.entries.into_iter().map(Into::into).collect(),
        truncated: result.truncated,
    }))
}
