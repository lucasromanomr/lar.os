//! Enable app addresses after explicit consent to the public exposure.

use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::{Extension, Json};
use lar_application::cloudflare::AppAddressConsent;
use lar_domain::cloudflare::parse_tunnel_host;
use lar_domain::gateway::Hostname;
use serde::Deserialize;
use ts_rs::TS;

use super::AppAddressesState;
use crate::{error::ApiError, gateway::CloudflareRequest};

/// Body of `PUT /api/v1/cloudflare/app-addresses`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EnableAppAddressesBody {
    /// The chosen public LarOS name.
    pub hostname: String,
    /// Confirms that enabled addresses become reachable through LarOS sign-in.
    #[serde(default)]
    pub confirm_exposure: bool,
    /// Confirms replacing the origin of a hand-made ingress rule, when applicable.
    #[serde(default)]
    pub confirm_adoption: bool,
    /// Allows publishing a new LarOS name during this activation.
    #[ts(optional)]
    pub create_name: Option<bool>,
    /// Automatically assign addresses to eligible apps. Defaults to true.
    #[ts(optional)]
    pub auto_new_apps: Option<bool>,
}

/// Enables the wildcard. Only the gateway's extension establishes tunnel provenance.
pub(super) async fn handle(
    State(state): State<AppAddressesState>,
    tunnel: Option<Extension<CloudflareRequest>>,
    headers: HeaderMap,
    uri: Uri,
    body: Result<Json<EnableAppAddressesBody>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(body) = body?;
    let chosen = Hostname::parse(&body.hostname)?;
    let tunnel_host = tunnel.as_ref().map(|Extension(source)| &source.host);
    let request_host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .or_else(|| uri.authority().map(|authority| authority.as_str()))
        .and_then(parse_tunnel_host);
    state
        .enable
        .execute(
            &chosen,
            tunnel_host,
            request_host.as_ref(),
            state.trial,
            AppAddressConsent {
                expose_apps: body.confirm_exposure,
                change_ingress: body.confirm_adoption,
                create_name: body.create_name.unwrap_or(false),
                auto_new_apps: body.auto_new_apps.unwrap_or(true),
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
