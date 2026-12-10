use axum::Json;
use axum::extract::{Path, Query, State};
use lar_application::apps::GetContainerLogs;
use lar_domain::DomainError;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::AppsState;
use crate::error::ApiError;

/// Query of the log routes: `tail` lines from the end (default 200, at most 5000).
#[derive(Debug, Deserialize)]
pub struct TailQuery {
    tail: Option<String>,
}

impl TailQuery {
    pub fn tail(&self) -> Result<usize, DomainError> {
        match self.tail.as_deref() {
            None => Ok(GetContainerLogs::DEFAULT_TAIL),
            Some(raw) => raw
                .parse()
                .map_err(|_| DomainError::Invalid("tail must be a number".into())),
        }
    }
}

/// Body of `GET /api/v1/apps/containers/{id}/logs`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogsDto {
    pub lines: Vec<String>,
}

pub async fn handle(
    State(state): State<AppsState>,
    Path(id): Path<String>,
    Query(q): Query<TailQuery>,
) -> Result<Json<LogsDto>, ApiError> {
    let lines = state.logs.execute(&id, q.tail()?).await?;
    Ok(Json(LogsDto { lines }))
}
