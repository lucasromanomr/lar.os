use std::collections::BTreeMap;

use axum::Json;
use axum::extract::{Path, State};
use lar_application::apps::ComposeProblem;
use lar_domain::apps::AppId;
use serde::Serialize;
use ts_rs::TS;

use super::AppJobsState;
use super::compose::ComposeRequest;
use super::permissions_dto::PermissionsDto;
use crate::error::ApiError;

/// What an edited compose file would do.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ComposeCheckDto {
    /// Why the file cannot be saved; empty when it can.
    pub errors: Vec<ComposeProblemDto>,
    /// Powers the file asks for, with the app's settings applied.
    pub permissions: PermissionsDto,
}

/// A rule the file breaks, shaped like an error body: the UI words `code`
/// with `params`; `error` is the English text.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ComposeProblemDto {
    pub error: String,
    pub code: String,
    #[ts(type = "Record<string, string>")]
    pub params: BTreeMap<String, String>,
}

impl From<ComposeProblem> for ComposeProblemDto {
    fn from(p: ComposeProblem) -> Self {
        Self {
            error: p.message,
            code: p.code.to_owned(),
            params: p.params.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
        }
    }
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
        errors: check.errors.into_iter().map(Into::into).collect(),
        permissions: check.permissions.into(),
    }))
}
