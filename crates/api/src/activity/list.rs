use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use lar_application::activity::ListActivity;
use lar_domain::DomainError;
use lar_domain::activity::Change;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

use super::ActivityState;
use crate::error::ApiError;

/// Query of `GET /api/v1/activity`: `before` an id for the next page, `limit` 1–500.
#[derive(Debug, Deserialize)]
pub struct ActivityQuery {
    before: Option<String>,
    limit: Option<String>,
}

/// One recorded change.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ActivityChangeDto {
    #[ts(type = "number")]
    pub id: i64,
    pub at: String,
    pub user: String,
    pub method: String,
    pub path: String,
    pub status: u16,
    pub address: Option<String>,
}

impl From<Change> for ActivityChangeDto {
    fn from(c: Change) -> Self {
        Self {
            id: c.id,
            at: OffsetDateTime::from(c.at).format(&Rfc3339).unwrap_or_default(),
            user: c.change.user,
            method: c.change.method,
            path: c.change.path,
            status: c.change.status,
            address: c.change.address,
        }
    }
}

/// Body of `GET /api/v1/activity`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ActivityPageDto {
    pub items: Vec<ActivityChangeDto>,
    /// Pass as `before` for the next page; `null` at the end.
    #[ts(type = "number | null")]
    pub next: Option<i64>,
}

fn number<T: std::str::FromStr>(raw: Option<&str>, name: &str) -> Result<Option<T>, DomainError> {
    raw.map(|r| {
        r.parse()
            .map_err(|_| DomainError::Invalid(format!("{name} must be a number")))
    })
    .transpose()
}

/// `GET /api/v1/activity`.
pub async fn handle(
    State(state): State<ActivityState>,
    q: Result<Query<ActivityQuery>, QueryRejection>,
) -> Result<Json<ActivityPageDto>, ApiError> {
    let Query(q) = q?;
    let limit = number(q.limit.as_deref(), "limit")?.unwrap_or(ListActivity::DEFAULT_LIMIT);
    let items = state
        .list
        .execute(number(q.before.as_deref(), "before")?, limit)
        .await?;
    let full = items.len() == usize::try_from(limit.clamp(1, 500)).unwrap_or(usize::MAX);
    let next = if full { items.last().map(|c| c.id) } else { None };
    Ok(Json(ActivityPageDto {
        items: items.into_iter().map(Into::into).collect(),
        next,
    }))
}
