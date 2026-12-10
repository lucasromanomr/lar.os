use axum::Json;
use axum::extract::State;
use lar_domain::files::{RelativePath, SidebarPlaces};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::FilesState;
use crate::error::ApiError;

/// The folders pinned in the Files sidebar, in order. Used by `GET` and `PUT /api/v1/files/sidebar`.
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SidebarDto {
    /// `null` until the sidebar is first changed: the UI shows its defaults.
    pub places: Option<Vec<String>>,
}

impl From<Option<SidebarPlaces>> for SidebarDto {
    fn from(places: Option<SidebarPlaces>) -> Self {
        Self {
            places: places.map(|p| p.as_slice().iter().map(RelativePath::to_string).collect()),
        }
    }
}

/// `GET /api/v1/files/sidebar`.
pub async fn handle(State(state): State<FilesState>) -> Result<Json<SidebarDto>, ApiError> {
    Ok(Json(state.get_sidebar.execute().await?.into()))
}
