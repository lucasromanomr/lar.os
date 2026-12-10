use std::sync::Arc;

use axum::Json;
use axum::extract::{Query, State};
use lar_application::store::StoreAppFilter;
use lar_domain::store::{Language, SearchText, StoreApp};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{LangQuery, StoreState};
use crate::error::ApiError;

/// Query of `GET /api/v1/store/apps`: all optional.
#[derive(Debug, Deserialize)]
pub struct AppsQuery {
    category: Option<String>,
    q: Option<String>,
    #[serde(flatten)]
    lang: LangQuery,
}

/// One app in a store listing: light, without description or Compose file.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoreAppSummaryDto {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub category: String,
    pub developer: String,
    pub icon: String,
    pub thumbnail: Option<String>,
    pub architectures: Vec<String>,
    pub version: String,
    pub web_port: Option<u16>,
}

impl StoreAppSummaryDto {
    pub fn new(app: &StoreApp, lang: Language) -> Self {
        Self {
            id: app.id.to_string(),
            name: app.name.clone(),
            tagline: app.tagline.get(lang).to_owned(),
            category: app.category.clone(),
            developer: app.developer.clone(),
            icon: app.icon.clone(),
            thumbnail: app.thumbnail.clone(),
            architectures: app.architectures.clone(),
            version: app.version.clone(),
            web_port: app.web_port,
        }
    }

    pub(super) fn list(apps: &[Arc<StoreApp>], lang: Language) -> Vec<Self> {
        apps.iter().map(|a| Self::new(a, lang)).collect()
    }
}

pub async fn handle(
    State(state): State<StoreState>,
    Query(q): Query<AppsQuery>,
) -> Result<Json<Vec<StoreAppSummaryDto>>, ApiError> {
    let lang = q.lang.language()?;
    let filter = StoreAppFilter {
        category: q.category.filter(|c| !c.trim().is_empty()),
        query: q.q.as_deref().and_then(SearchText::new),
    };
    let apps = state.list_apps.execute(&filter).await?;
    Ok(Json(StoreAppSummaryDto::list(&apps, lang)))
}
