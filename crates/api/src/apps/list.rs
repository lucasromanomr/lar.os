use axum::Json;
use axum::extract::State;
use lar_application::apps::AppsOverview;
use serde::Serialize;
use ts_rs::TS;

use super::{AppDto, AppsState, ContainerDto};
use crate::error::ApiError;

/// Body of `GET /api/v1/apps`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppsOverviewDto {
    /// `false` when Docker could not be reached; app statuses are then `unknown`.
    pub docker_available: bool,
    pub apps: Vec<AppDto>,
    /// Containers the LarOS does not manage.
    pub other_containers: Vec<ContainerDto>,
}

impl From<AppsOverview> for AppsOverviewDto {
    fn from(o: AppsOverview) -> Self {
        Self {
            docker_available: o.docker_available,
            apps: o.apps.into_iter().map(Into::into).collect(),
            other_containers: o.other_containers.into_iter().map(Into::into).collect(),
        }
    }
}

pub async fn handle(State(state): State<AppsState>) -> Result<Json<AppsOverviewDto>, ApiError> {
    Ok(Json(state.list.execute().await?.into()))
}
