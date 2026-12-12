//! Administrative CRUD for group memberships and permissions.
use super::AppAccessState;
use crate::error::ApiError;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::app_access::AccessGroup;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Group editor payload. Creation has no id and revision zero.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AccessGroupDto {
    #[ts(type = "number | null")]
    pub id: Option<i64>,
    #[ts(type = "number")]
    pub revision: i64,
    pub name: String,
    #[ts(type = "number[]")]
    pub members: Vec<i64>,
    pub apps: Vec<String>,
}

impl From<AccessGroup> for AccessGroupDto {
    fn from(value: AccessGroup) -> Self {
        Self {
            id: value.id,
            revision: value.revision,
            name: value.name,
            members: value.members.into_iter().collect(),
            apps: value.apps.iter().map(str::to_owned).collect(),
        }
    }
}

pub(super) async fn list(State(state): State<AppAccessState>) -> Result<Json<Vec<AccessGroupDto>>, ApiError> {
    Ok(Json(
        state.groups.list().await?.into_iter().map(Into::into).collect(),
    ))
}

pub(super) async fn save(
    State(state): State<AppAccessState>,
    Json(group): Json<AccessGroupDto>,
) -> Result<Json<AccessGroupDto>, ApiError> {
    let saved = state
        .groups
        .save(group.id, group.revision, &group.name, &group.members, &group.apps)
        .await?;
    Ok(Json(saved.into()))
}

pub(super) async fn remove(
    State(state): State<AppAccessState>,
    Path((id, revision)): Path<(i64, i64)>,
) -> Result<StatusCode, ApiError> {
    state.groups.remove(id, revision).await?;
    Ok(StatusCode::NO_CONTENT)
}
