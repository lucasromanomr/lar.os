use axum::extract::State;
use axum::{Extension, Json};
use lar_application::apps::AppsOverview;
use lar_domain::auth::User;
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

/// `GET /api/v1/apps`. A member only gets the apps granted to them, and no other containers.
pub async fn handle(
    State(state): State<AppsState>,
    user: Option<Extension<User>>,
) -> Result<Json<AppsOverviewDto>, ApiError> {
    let mut overview = state.list.execute().await?;
    if let Some(Extension(user)) = user
        && let Some(granted) = state.access.execute(&user).await?
    {
        overview.apps.retain(|a| granted.allows(a.app.id.as_str()));
        overview.other_containers.clear();
    }
    Ok(Json(overview.into()))
}
