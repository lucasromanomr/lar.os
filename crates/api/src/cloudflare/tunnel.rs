//! `/tunnel`: the connector and its token.

use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use lar_application::cloudflare::TunnelOverview;
use lar_domain::DomainError;
use lar_domain::cloudflare::{ConnectorState, TunnelToken};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::CloudflareState;
use crate::error::ApiError;

/// What the connector container is doing.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ConnectorStateDto {
    Absent,
    Running,
    /// Crashing and restarting, often a revoked token.
    Restarting,
    Stopped,
    DockerUnavailable,
}

/// The tunnel screen's data. The token never comes back.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TunnelDto {
    pub configured: bool,
    pub tunnel_id: Option<String>,
    pub connector: ConnectorStateDto,
    /// A Cloudflare API token is saved (`PUT /api/v1/certificates/dns/cloudflare`),
    /// so host names can be published.
    pub api_token_configured: bool,
    /// Open connections to Cloudflare, when the API could tell.
    pub connections: Option<u32>,
    /// Whether LarOS created the saved tunnel.
    pub created_by_laros: bool,
}

/// Body of `PUT /tunnel`: the token, or the whole command Cloudflare shows.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SetTunnelRequest {
    pub token: String,
}

impl std::fmt::Debug for SetTunnelRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // A secret: never printed.
        f.debug_struct("SetTunnelRequest").finish_non_exhaustive()
    }
}

impl From<TunnelOverview> for TunnelDto {
    fn from(o: TunnelOverview) -> Self {
        Self {
            configured: o.tunnel_id.is_some(),
            tunnel_id: o.tunnel_id,
            api_token_configured: o.api_token_configured,
            connections: o.connections,
            created_by_laros: o.created_by_laros,
            connector: match o.connector {
                ConnectorState::Absent => ConnectorStateDto::Absent,
                ConnectorState::Running => ConnectorStateDto::Running,
                ConnectorState::Restarting => ConnectorStateDto::Restarting,
                ConnectorState::Stopped => ConnectorStateDto::Stopped,
                ConnectorState::DockerUnavailable => ConnectorStateDto::DockerUnavailable,
            },
        }
    }
}

/// `GET /api/v1/cloudflare/tunnel`.
pub async fn get(State(state): State<CloudflareState>) -> Result<Json<TunnelDto>, ApiError> {
    Ok(Json(state.get_tunnel.execute().await?.into()))
}

/// `PUT /api/v1/cloudflare/tunnel`: save the token and (re)create the connector.
/// Waits for the image download, so it can take a minute the first time.
pub async fn put(
    State(state): State<CloudflareState>,
    Json(req): Json<SetTunnelRequest>,
) -> Result<Json<TunnelDto>, ApiError> {
    state.set_tunnel.execute(TunnelToken::parse(&req.token)?).await?;
    Ok(Json(state.get_tunnel.execute().await?.into()))
}

/// Query options for disconnecting a tunnel.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteTunnelQuery {
    /// Also delete a tunnel created by LarOS when explicitly requested.
    #[serde(default)]
    delete_on_cloudflare: bool,
}

/// `DELETE /api/v1/cloudflare/tunnel`: remove the connector and the token (204).
pub async fn delete(
    State(state): State<CloudflareState>,
    Query(query): Query<DeleteTunnelQuery>,
) -> Result<StatusCode, ApiError> {
    // Complete the disconnect or rollback even when the client hangs up.
    tokio::spawn(async move { state.remove_tunnel.execute(query.delete_on_cloudflare).await })
        .await
        .map_err(|_| DomainError::external("cloudflare disconnect", "task failed"))??;
    Ok(StatusCode::NO_CONTENT)
}
