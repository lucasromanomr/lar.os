use axum::Json;
use axum::extract::{Path, State};
use lar_application::apps::AppCompose;
use lar_domain::apps::AppId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::AppJobsState;
use crate::error::ApiError;

/// An app's editable compose file.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppComposeDto {
    /// The app's original file; its settings still apply on top of it.
    pub yaml: String,
    /// Whether it differs from the file the app came with.
    pub edited: bool,
}

/// Body of `POST /compose/check` and `PUT /compose`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ComposeRequest {
    pub yaml: String,
}

impl From<AppCompose> for AppComposeDto {
    fn from(c: AppCompose) -> Self {
        Self {
            yaml: c.yaml,
            edited: c.edited,
        }
    }
}

/// `GET /api/v1/apps/{id}/compose`: the compose file the user can edit.
pub async fn handle(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
) -> Result<Json<AppComposeDto>, ApiError> {
    Ok(Json(state.compose.execute(&AppId::parse(&id)?).await?.into()))
}
