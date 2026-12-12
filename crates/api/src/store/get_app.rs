use axum::Json;
use axum::extract::{Path, Query, State};
use lar_application::store::ListedApp;
use lar_domain::store::{AppId, Language};
use serde::Serialize;
use ts_rs::TS;

use super::{LangQuery, StoreState, StoreVerificationDto};
use crate::error::ApiError;

/// Wire format of `GET /api/v1/store/apps/{id}`: everything about one app.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoreAppDto {
    pub id: String,
    pub store_id: String,
    pub name: String,
    pub tagline: String,
    pub description: String,
    pub release_notes: String,
    pub category: String,
    pub developer: String,
    pub author: String,
    pub icon: String,
    pub thumbnail: Option<String>,
    pub screenshots: Vec<String>,
    pub architectures: Vec<String>,
    pub main_service: String,
    pub web_port: Option<u16>,
    pub web_path: String,
    pub version: String,
    pub updated_at: Option<String>,
    /// Whether the app is made for this server's architecture (only those can be installed).
    pub runs_here: bool,
    /// Whether installing it grants powers beyond an isolated container.
    pub system_access: bool,
    /// The catalog's original Compose file.
    pub compose: String,
    // Present only for the exact reviewed release from the LarOS selection.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub verification: Option<StoreVerificationDto>,
}

impl StoreAppDto {
    fn new(listed: &ListedApp, lang: Language, verification: Option<StoreVerificationDto>) -> Self {
        let a = &listed.app;
        Self {
            id: a.id.to_string(),
            store_id: a.store_id.clone(),
            name: a.name.clone(),
            tagline: a.tagline.get(lang).to_owned(),
            description: a.description.get(lang).to_owned(),
            release_notes: a.release_notes.get(lang).to_owned(),
            category: a.category.clone(),
            developer: a.developer.clone(),
            author: a.author.clone(),
            icon: a.icon.clone(),
            thumbnail: a.thumbnail.clone(),
            screenshots: a.screenshots.clone(),
            architectures: a.architectures.clone(),
            main_service: a.main_service.clone(),
            web_port: a.web_port,
            web_path: a.web_path.clone(),
            version: a.version.clone(),
            updated_at: a.updated_at.clone(),
            runs_here: listed.runs_here,
            system_access: listed.system_access,
            compose: a.compose.clone(),
            verification,
        }
    }
}

pub async fn handle(
    State(state): State<StoreState>,
    Path(id): Path<String>,
    Query(q): Query<LangQuery>,
) -> Result<Json<StoreAppDto>, ApiError> {
    let lang = q.language()?;
    let id = AppId::parse(&id)?;
    let app = state.get_app.execute(&id).await?;
    let verification = state.get_app.verification(&app).map(Into::into);
    Ok(Json(StoreAppDto::new(&app, lang, verification)))
}
