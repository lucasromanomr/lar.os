//! `/tunnel`: the connector and its token.

use axum::Json;
use axum::extract::{Query, State, rejection::JsonRejection};
use axum::http::StatusCode;
use lar_application::cloudflare::TunnelOverview;
use lar_domain::DomainError;
use lar_domain::cloudflare::{CloudflareDisplayName, ConnectorState, CredentialKind, TunnelToken};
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

/// Source of the saved Cloudflare API credential.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CloudflareCredentialDto {
    /// There is no saved API credential.
    None,
    /// A pasted Cloudflare API key.
    ApiKey,
    /// A Cloudflare OAuth grant.
    #[serde(rename = "oauth")]
    OAuth,
}

/// The tunnel screen's data. The token never comes back.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TunnelDto {
    pub configured: bool,
    pub tunnel_id: Option<String>,
    /// Cloudflare tunnel name, when known.
    pub tunnel_name: Option<String>,
    /// Account name learned during Connect, when known.
    pub account_name: Option<String>,
    pub connector: ConnectorStateDto,
    /// A credential is saved for publishing hostnames.
    pub api_token_configured: bool,
    /// Which credential is saved.
    pub credential: CloudflareCredentialDto,
    /// The saved grant needs a new sign-in.
    pub reconnect_needed: bool,
    /// This build can start a new Cloudflare OAuth sign-in.
    pub oauth_available: bool,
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

impl TunnelDto {
    fn from_overview(o: TunnelOverview, oauth_available: bool) -> Self {
        Self {
            configured: o.tunnel_id.is_some(),
            tunnel_id: o.tunnel_id,
            tunnel_name: o.tunnel_name.map(CloudflareDisplayName::into_string),
            account_name: o.account_name.map(CloudflareDisplayName::into_string),
            api_token_configured: o.credential.kind != CredentialKind::None,
            credential: match o.credential.kind {
                CredentialKind::None => CloudflareCredentialDto::None,
                CredentialKind::ApiKey => CloudflareCredentialDto::ApiKey,
                CredentialKind::OAuth => CloudflareCredentialDto::OAuth,
            },
            reconnect_needed: o.credential.reconnect_needed,
            oauth_available,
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

pub(super) async fn overview(state: &CloudflareState) -> Result<TunnelDto, DomainError> {
    Ok(TunnelDto::from_overview(
        state.get_tunnel.execute().await?,
        state.oauth.start.available(),
    ))
}

/// `GET /api/v1/cloudflare/tunnel`.
pub async fn get(State(state): State<CloudflareState>) -> Result<Json<TunnelDto>, ApiError> {
    Ok(Json(overview(&state).await?))
}

/// `PUT /api/v1/cloudflare/tunnel`: save the token and (re)create the connector.
/// Waits for the image download, so it can take a minute the first time.
pub async fn put(
    State(state): State<CloudflareState>,
    body: Result<Json<SetTunnelRequest>, JsonRejection>,
) -> Result<Json<TunnelDto>, ApiError> {
    let Json(req) = body.map_err(|_| DomainError::Invalid("invalid Cloudflare tunnel request".into()))?;
    state.set_tunnel.execute(TunnelToken::parse(&req.token)?).await?;
    Ok(Json(overview(&state).await?))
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
