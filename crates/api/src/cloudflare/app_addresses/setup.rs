//! Read-only discovery for the Cloudflare app-address setup.

use axum::Json;
use axum::extract::State;
use axum::http::header;
use axum::response::IntoResponse;
use lar_application::cloudflare::{AppAddressSetup, SetupName};
use serde::Serialize;
use ts_rs::TS;

use super::AppAddressesState;
use crate::error::ApiError;

/// The proposed way to make LarOS reachable in a zone.
#[derive(Debug, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum AppAddressSetupNameDto {
    /// Use an existing LarOS publication.
    Published { hostname: String },
    /// Adopt a rule created in the Cloudflare dashboard.
    HandMade { hostname: String, service: String },
    /// Publish a new LarOS name.
    New { hostname: String },
}

impl From<SetupName> for AppAddressSetupNameDto {
    fn from(name: SetupName) -> Self {
        match name {
            SetupName::Published(hostname) => Self::Published {
                hostname: hostname.to_string(),
            },
            SetupName::HandMade { name, service } => Self::HandMade {
                hostname: name.to_string(),
                service,
            },
            SetupName::New(hostname) => Self::New {
                hostname: hostname.to_string(),
            },
        }
    }
}

/// One visible Cloudflare zone.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppAddressSetupZoneDto {
    /// The DNS zone name.
    pub zone: String,
    /// Whether this zone can hold automatic app addresses.
    pub supported: bool,
    /// The suggested publication, or null for an unsupported zone.
    pub proposal: Option<AppAddressSetupNameDto>,
}

/// Prerequisites and proposals for the setup step.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppAddressSetupDto {
    /// Whether the tunnel still needs to be saved.
    pub missing_tunnel: bool,
    /// Whether a usable Cloudflare credential is missing.
    pub missing_token: bool,
    /// Visible zones, including unsupported zones.
    pub zones: Vec<AppAddressSetupZoneDto>,
}

impl From<AppAddressSetup> for AppAddressSetupDto {
    fn from(setup: AppAddressSetup) -> Self {
        Self {
            missing_tunnel: setup.missing_tunnel,
            missing_token: setup.missing_token,
            zones: setup
                .zones
                .into_iter()
                .map(|zone| AppAddressSetupZoneDto {
                    zone: zone.zone,
                    supported: zone.proposal.is_some(),
                    proposal: zone.proposal.map(Into::into),
                })
                .collect(),
        }
    }
}

/// `GET /api/v1/cloudflare/app-addresses/setup`.
pub(super) async fn handle(State(state): State<AppAddressesState>) -> Result<impl IntoResponse, ApiError> {
    let setup = AppAddressSetupDto::from(state.setup.execute().await?);
    Ok(([(header::CACHE_CONTROL, "private, no-store")], Json(setup)))
}
