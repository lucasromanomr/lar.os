use axum::extract::{Query, State};
use axum::{Extension, Json};
use lar_application::apps::AppsOverview;
use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::auth::User;
use serde::{Deserialize, Serialize};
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

#[derive(Debug, Deserialize)]
pub struct AppQuery {
    id: Option<String>,
}

/// `GET /api/v1/apps[?id=<app>]`. A member only gets the apps granted to them, and no other containers.
pub async fn handle(
    State(state): State<AppsState>,
    user: Option<Extension<User>>,
    Query(query): Query<AppQuery>,
) -> Result<Json<AppsOverviewDto>, ApiError> {
    let mut overview = state.list.execute().await?;
    if let Some(Extension(user)) = user
        && let Some(granted) = state.access.execute(&user).await?
    {
        overview.apps.retain(|a| granted.allows(a.app.id.as_str()));
        overview.other_containers.clear();
    }
    if let Some(id) = query.id {
        let id = AppId::parse(&id)?;
        overview.apps.retain(|app| app.app.id == id);
        overview.other_containers.clear();
        if overview.apps.is_empty() {
            return Err(DomainError::NotFound("app".into()).into());
        }
    }
    Ok(Json(overview.into()))
}
