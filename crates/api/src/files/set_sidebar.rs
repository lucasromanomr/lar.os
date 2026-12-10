use axum::Json;
use axum::extract::State;
use lar_domain::files::RelativePath;
use serde::Deserialize;
use ts_rs::TS;

use super::{FilesState, SidebarDto};
use crate::error::ApiError;

/// Body of `PUT /api/v1/files/sidebar`: the whole new list, in order.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SetSidebarRequest {
    pub places: Vec<String>,
}

pub async fn handle(
    State(state): State<FilesState>,
    Json(req): Json<SetSidebarRequest>,
) -> Result<Json<SidebarDto>, ApiError> {
    let places = req
        .places
        .iter()
        .map(|p| RelativePath::parse(p))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(Some(state.set_sidebar.execute(places).await?).into()))
}
