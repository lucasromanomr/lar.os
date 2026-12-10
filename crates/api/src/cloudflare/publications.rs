//! `/publications`: host names published through the tunnel.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_application::cloudflare::PublishRequest;
use lar_domain::cloudflare::Publication;
use lar_domain::gateway::Hostname;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::CloudflareState;
use crate::error::ApiError;

/// One published host name.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PublicationDto {
    #[ts(type = "number")]
    pub id: i64,
    pub hostname: String,
    /// `https://<hostname>`, as visitors open it.
    pub url: String,
    /// The gateway route (app) it reaches; `null` means Lar's own interface.
    #[ts(type = "number | null")]
    pub route_id: Option<i64>,
    /// Lar added a route for this name and removes it on unpublish.
    pub created_route: bool,
    /// Lar created the DNS record and removes it on unpublish.
    pub created_dns_record: bool,
}

impl From<Publication> for PublicationDto {
    fn from(p: Publication) -> Self {
        Self {
            id: p.id,
            url: format!("https://{}", p.hostname),
            hostname: p.hostname.to_string(),
            route_id: p.route_id,
            created_route: p.created_route,
            created_dns_record: p.dns_record_id.is_some(),
        }
    }
}

/// Body of `POST /publications`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PublishBody {
    pub hostname: String,
    /// The app's gateway route; leave out to publish Lar itself.
    #[serde(default)]
    #[ts(type = "number | null", optional)]
    pub route_id: Option<i64>,
}

/// `GET /api/v1/cloudflare/publications`.
pub async fn list(State(state): State<CloudflareState>) -> Result<Json<Vec<PublicationDto>>, ApiError> {
    let all = state.list_publications.execute().await?;
    Ok(Json(all.into_iter().map(Into::into).collect()))
}

/// `POST /api/v1/cloudflare/publications` (201): DNS record, ingress rule and,
/// when needed, a gateway route for the name.
pub async fn create(
    State(state): State<CloudflareState>,
    Json(body): Json<PublishBody>,
) -> Result<(StatusCode, Json<PublicationDto>), ApiError> {
    let request = PublishRequest {
        hostname: Hostname::parse(&body.hostname)?,
        route_id: body.route_id,
    };
    let created = state.publish.execute(request).await?;
    Ok((StatusCode::CREATED, Json(created.into())))
}

/// `DELETE /api/v1/cloudflare/publications/{id}` (204).
pub async fn delete(
    State(state): State<CloudflareState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    state.unpublish.execute(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
