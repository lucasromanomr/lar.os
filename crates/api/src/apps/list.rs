//! The app listing and any public names visible from the request's origin.

use axum::extract::{Query, State};
use axum::http::header;
use axum::response::IntoResponse;
use axum::{Extension, Json};
use lar_application::apps::AppsOverview;
use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::auth::User;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{AppDto, AppPublicAddressDto, AppsState, ContainerDto, app::PublicAppAccessDto};
use crate::{error::ApiError, gateway::CloudflareRequest};

/// Body of `GET /api/v1/apps`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppsOverviewDto {
    /// `false` when Docker could not be reached; app statuses are then `unknown`.
    pub docker_available: bool,
    /// Apps visible to the requesting user.
    pub apps: Vec<AppDto>,
    /// Containers the LarOS does not manage.
    pub other_containers: Vec<ContainerDto>,
    /// The overview was requested through an HTTPS LarOS publication.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub through_tunnel: Option<bool>,
}

impl From<AppsOverview> for AppsOverviewDto {
    fn from(o: AppsOverview) -> Self {
        Self {
            docker_available: o.docker_available,
            apps: o.apps.into_iter().map(Into::into).collect(),
            other_containers: o.other_containers.into_iter().map(Into::into).collect(),
            through_tunnel: None,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct AppQuery {
    id: Option<String>,
    #[serde(default)]
    address: bool,
}

/// `GET /api/v1/apps[?id=<app>]`. A member only gets the apps granted to them, and no other containers.
pub async fn handle(
    State(state): State<AppsState>,
    user: Option<Extension<User>>,
    tunnel: Option<Extension<CloudflareRequest>>,
    Query(query): Query<AppQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let mut overview = state.list.execute().await?;
    if let Some(Extension(user)) = &user
        && let Some(granted) = state.access.execute(user).await?
    {
        overview.apps.retain(|a| granted.allows(a.app.id.as_str()));
        overview.other_containers.clear();
    }
    let id = query.id.as_deref().map(AppId::parse).transpose()?;
    if let Some(id) = &id {
        overview.apps.retain(|app| &app.app.id == id);
        overview.other_containers.clear();
        if overview.apps.is_empty() {
            return Err(DomainError::NotFound("app".into()).into());
        }
    }
    let mut response = AppsOverviewDto::from(overview);
    if let (Some(Extension(source)), Some(public_hosts)) = (tunnel, &state.public_hosts)
        && source.https
    {
        let ids = response.apps.iter().map(|app| app.id.as_str()).collect();
        if let Some(mut hosts) = public_hosts.execute(&source.host, &ids).await? {
            response.through_tunnel = Some(true);
            for app in &mut response.apps {
                app.public_access = Some(match hosts.remove(&app.id) {
                    Some(host) => {
                        app.public_host = Some(host.host.to_string());
                        match host.automatic_frame_allowed {
                            Some(true) => PublicAppAccessDto::Automatic,
                            Some(false) => PublicAppAccessDto::AutomaticTab,
                            None => PublicAppAccessDto::Publication,
                        }
                    }
                    None => PublicAppAccessDto::Unavailable,
                });
            }
        }
    }
    if query.address
        && user.is_some()
        && let (Some(id), Some(hosts), Some(app)) = (&id, &state.public_hosts, response.apps.first_mut())
    {
        app.display_address = display_address(hosts, id, app).await?;
    }
    Ok(([(header::CACHE_CONTROL, "private, no-store")], Json(response)))
}

async fn display_address(
    hosts: &lar_application::cloudflare::ListAppPublicHosts,
    id: &AppId,
    app: &AppDto,
) -> Result<Option<AppPublicAddressDto>, DomainError> {
    if let Some(hostname) = &app.public_host {
        return Ok(Some(AppPublicAddressDto {
            hostname: hostname.clone(),
            published: matches!(app.public_access, Some(PublicAppAccessDto::Publication)),
        }));
    }
    if app.public_access.is_some() {
        return Ok(None);
    }
    Ok(hosts
        .display_address(id)
        .await?
        .map(|(hostname, published)| AppPublicAddressDto {
            hostname: hostname.to_string(),
            published,
        }))
}
