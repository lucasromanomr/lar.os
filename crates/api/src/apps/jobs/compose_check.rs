use axum::Json;
use axum::extract::{Path, State};
use lar_domain::apps::AppId;
use serde::Serialize;
use ts_rs::TS;

use super::AppJobsState;
use super::compose::ComposeRequest;
use super::plan::PermissionsDto;
use crate::error::ApiError;

/// What an edited compose file would do.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ComposeCheckDto {
    /// Why the file cannot be saved; empty when it can.
    pub errors: Vec<String>,
    /// Powers the file asks for, with the app's settings applied.
    pub permissions: PermissionsDto,
}

/// `POST /api/v1/apps/{id}/compose/check`: checks a file without changing anything.
pub async fn handle(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
    Json(req): Json<ComposeRequest>,
) -> Result<Json<ComposeCheckDto>, ApiError> {
    let check = state
        .check_compose
        .execute(&AppId::parse(&id)?, &req.yaml)
        .await?;
    Ok(Json(ComposeCheckDto {
        errors: check.errors,
        permissions: check.permissions.into(),
    }))
}
