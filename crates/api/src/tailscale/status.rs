//! `GET /status`: where the Tailscale client stands.

use axum::Json;
use axum::extract::State;
use lar_domain::tailscale::{TailscalePeer, TailscaleState as Client, TailscaleStatus};
use serde::Serialize;
use ts_rs::TS;

use super::TailscaleState;
use crate::error::ApiError;

/// The client's state; the UI picks the screen and the button from it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TailscaleStateDto {
    NotInstalled,
    ServiceDown,
    MissingTun,
    NeedsLogin,
    Starting,
    Running,
    Stopped,
}

/// Another device on the tailnet.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TailscalePeerDto {
    pub name: String,
    pub dns_name: String,
    pub os: String,
    pub online: bool,
    pub ips: Vec<String>,
}

/// The status screen's data.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TailscaleStatusDto {
    pub state: TailscaleStateDto,
    /// Sign-in link while a browser sign-in is waiting (always `https://`).
    pub auth_url: Option<String>,
    pub hostname: Option<String>,
    /// `<machine>.<tailnet>.ts.net`.
    pub dns_name: Option<String>,
    pub ips: Vec<String>,
    pub tailnet: Option<String>,
    /// HTTPS is enabled for the tailnet in Tailscale's admin console.
    pub https_enabled: bool,
    pub peers: Vec<TailscalePeerDto>,
}

/// `GET /api/v1/tailscale/status`.
pub async fn handle(State(state): State<TailscaleState>) -> Result<Json<TailscaleStatusDto>, ApiError> {
    Ok(Json(state.status.execute().await?.into()))
}

impl From<TailscaleStatus> for TailscaleStatusDto {
    fn from(s: TailscaleStatus) -> Self {
        Self {
            state: match s.state {
                Client::NotInstalled => TailscaleStateDto::NotInstalled,
                Client::ServiceDown => TailscaleStateDto::ServiceDown,
                Client::MissingTun => TailscaleStateDto::MissingTun,
                Client::NeedsLogin => TailscaleStateDto::NeedsLogin,
                Client::Starting => TailscaleStateDto::Starting,
                Client::Running => TailscaleStateDto::Running,
                Client::Stopped => TailscaleStateDto::Stopped,
            },
            auth_url: s.auth_url,
            hostname: s.hostname,
            dns_name: s.dns_name,
            ips: s.ips.iter().map(ToString::to_string).collect(),
            tailnet: s.tailnet,
            https_enabled: s.https_enabled,
            peers: s.peers.into_iter().map(TailscalePeerDto::from).collect(),
        }
    }
}

impl From<TailscalePeer> for TailscalePeerDto {
    fn from(p: TailscalePeer) -> Self {
        Self {
            name: p.name,
            dns_name: p.dns_name,
            os: p.os,
            online: p.online,
            ips: p.ips.iter().map(ToString::to_string).collect(),
        }
    }
}
