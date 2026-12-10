use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde::Deserialize;

use super::{AppsState, flag};
use crate::error::ApiError;

/// Query of `DELETE /api/v1/apps/{id}`: `deleteData=1` also removes volumes and `AppData/<id>`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallQuery {
    delete_data: Option<String>,
}

pub async fn handle(
    State(state): State<AppsState>,
    Path(id): Path<String>,
    Query(q): Query<UninstallQuery>,
) -> Result<StatusCode, ApiError> {
    state
        .uninstall
        .execute(&id, flag(q.delete_data.as_deref()))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
