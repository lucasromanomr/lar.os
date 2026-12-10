use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use lar_application::system::ListProcesses;
use lar_domain::DomainError;
use lar_domain::system::{ProcessInfo, ProcessSort};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::SystemState;
use crate::error::ApiError;

/// Query of `GET /api/v1/system/processes`. Kept as text so bad values get our
/// JSON error body instead of axum's plain-text rejection.
#[derive(Debug, Deserialize)]
pub struct ProcessesQuery {
    sort: Option<String>,
    limit: Option<String>,
}

/// One row of `GET /api/v1/system/processes`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProcessDto {
    pub pid: u32,
    pub name: String,
    pub user: String,
    pub cpu_percent: f32,
    #[ts(type = "number")]
    pub memory_bytes: u64,
    pub command: String,
}

impl From<ProcessInfo> for ProcessDto {
    fn from(p: ProcessInfo) -> Self {
        Self {
            pid: p.pid,
            name: p.name,
            user: p.user,
            cpu_percent: p.cpu_percent,
            memory_bytes: p.memory_bytes,
            command: p.command,
        }
    }
}

pub async fn handle(
    State(state): State<SystemState>,
    q: Result<Query<ProcessesQuery>, QueryRejection>,
) -> Result<Json<Vec<ProcessDto>>, ApiError> {
    let Query(q) = q?;
    let sort = q.sort.as_deref().map_or(Ok(ProcessSort::default()), str::parse)?;
    let limit = match q.limit.as_deref() {
        None => ListProcesses::DEFAULT_LIMIT,
        Some(raw) => raw
            .parse()
            .map_err(|_| DomainError::Invalid("limit must be a number".into()))?,
    };
    let list = state.list_processes.execute(sort, limit).await?;
    Ok(Json(list.into_iter().map(Into::into).collect()))
}
