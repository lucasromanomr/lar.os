//! The administrator's startup rules and the current wait, if any.

use axum::Json;
use axum::extract::{Path, State};
use lar_domain::apps::{AppDependency, AppId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::AppsState;
use crate::error::ApiError;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct AppDependencyDto {
    pub id: String,
    pub required: bool,
    pub approved: bool,
}

impl TryFrom<AppDependencyDto> for AppDependency {
    type Error = lar_domain::DomainError;

    fn try_from(value: AppDependencyDto) -> Result<Self, Self::Error> {
        Ok(Self {
            id: AppId::parse(&value.id)?,
            required: value.required,
            approved: value.approved,
        })
    }
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppDependenciesDto {
    pub links: Vec<AppDependencyDto>,
    pub waiting_for: Option<String>,
}

pub async fn handle(
    State(state): State<AppsState>,
    Path(id): Path<String>,
) -> Result<Json<AppDependenciesDto>, ApiError> {
    let id = AppId::parse(&id)?;
    let links = state.control.dependencies(&id).await?;
    Ok(Json(AppDependenciesDto {
        links: links
            .into_iter()
            .map(|link| AppDependencyDto {
                id: link.id.to_string(),
                required: link.required,
                approved: link.approved,
            })
            .collect(),
        waiting_for: state.control.waiting_for(&id).map(|id| id.to_string()),
    }))
}
