use axum::Json;
use axum::extract::{Query, State};
use lar_application::store::{ListedApp, StoreAppFilter, StoreSort};
use lar_domain::DomainError;
use lar_domain::store::{Language, SearchText, StoreApp};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{LangQuery, StoreState};
use crate::error::ApiError;

/// Query of `GET /api/v1/store/apps`: all optional. `arch=all` also lists apps
/// made for other architectures; `sort=updated` puts the most recently changed first;
/// `source` keeps one source's apps; `access=none` leaves out apps that ask for system access.
#[derive(Debug, Deserialize)]
pub struct AppsQuery {
    category: Option<String>,
    q: Option<String>,
    arch: Option<String>,
    sort: Option<String>,
    source: Option<String>,
    access: Option<String>,
    #[serde(flatten)]
    lang: LangQuery,
}

impl AppsQuery {
    fn filter(&self) -> Result<StoreAppFilter, DomainError> {
        let all_architectures = match self.arch.as_deref() {
            None | Some("") | Some("here") => false,
            Some("all") => true,
            Some(other) => return Err(DomainError::Invalid(format!("unknown arch filter {other}"))),
        };
        let sort = match self.sort.as_deref() {
            None | Some("") | Some("name") => StoreSort::Name,
            Some("updated") => StoreSort::Updated,
            Some(other) => return Err(DomainError::Invalid(format!("unknown sort {other}"))),
        };
        let without_system_access = match self.access.as_deref() {
            None | Some("") | Some("any") => false,
            Some("none") => true,
            Some(other) => return Err(DomainError::Invalid(format!("unknown access filter {other}"))),
        };
        Ok(StoreAppFilter {
            category: self.category.clone().filter(|c| !c.trim().is_empty()),
            query: self.q.as_deref().and_then(SearchText::new),
            source: self.source.clone().filter(|s| !s.trim().is_empty()),
            all_architectures,
            sort,
            without_system_access,
        })
    }
}

/// One app in a store listing: light, without description or Compose file.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoreAppSummaryDto {
    pub id: String,
    /// The source the app comes from (`casaos`, or an added store's id).
    pub store_id: String,
    pub name: String,
    pub tagline: String,
    pub category: String,
    pub developer: String,
    pub icon: String,
    pub thumbnail: Option<String>,
    pub architectures: Vec<String>,
    pub version: String,
    pub web_port: Option<u16>,
    /// When the catalog last changed the app, as the catalog wrote it (usually `YYYY-MM-DD`).
    pub updated_at: Option<String>,
    /// Whether the app is made for this server's architecture (only those can be installed).
    pub runs_here: bool,
    /// Whether installing it grants powers beyond an isolated container
    /// (host network, privileged mode, devices, Docker, system folders).
    pub system_access: bool,
}

impl StoreAppSummaryDto {
    /// A listing entry; `runs_here` says whether this server can install it and
    /// `system_access` whether it asks for system access.
    pub fn new(app: &StoreApp, runs_here: bool, system_access: bool, lang: Language) -> Self {
        Self {
            id: app.id.to_string(),
            store_id: app.store_id.clone(),
            name: app.name.clone(),
            tagline: app.tagline.get(lang).to_owned(),
            category: app.category.clone(),
            developer: app.developer.clone(),
            icon: app.icon.clone(),
            thumbnail: app.thumbnail.clone(),
            architectures: app.architectures.clone(),
            version: app.version.clone(),
            web_port: app.web_port,
            updated_at: app.updated_at.clone(),
            runs_here,
            system_access,
        }
    }

    fn list(apps: &[ListedApp], lang: Language) -> Vec<Self> {
        apps.iter()
            .map(|l| Self::new(&l.app, l.runs_here, l.system_access, lang))
            .collect()
    }
}

pub async fn handle(
    State(state): State<StoreState>,
    Query(q): Query<AppsQuery>,
) -> Result<Json<Vec<StoreAppSummaryDto>>, ApiError> {
    let lang = q.lang.language()?;
    let filter = q.filter()?;
    let apps = state.list_apps.execute(&filter).await?;
    Ok(Json(StoreAppSummaryDto::list(&apps, lang)))
}
