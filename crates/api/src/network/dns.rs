//! `GET` and `PUT /api/v1/network/dns`: the server's own DNS servers
//! (`docs/features/dns.md`). Its own state, merged into the network routes.

use std::net::IpAddr;

use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::routing::get;
use axum::{Json, Router};
use lar_application::network::{DnsStatus, GetDns, SetDns};
use lar_domain::network::{DnsChoice, DnsProvider};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::ApiError;

/// Use cases of the DNS group.
#[derive(Debug, Clone)]
pub struct DnsState {
    pub get: GetDns,
    pub set: SetDns,
}

/// The DNS routes, relative to `/api/v1/network`.
pub fn dns_routes(state: DnsState) -> Router {
    Router::new()
        .route("/dns", get(read).put(write))
        .with_state(state)
}

/// Where the servers come from.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DnsProviderDto {
    Router,
    Cloudflare,
    Google,
    Custom,
}

impl From<DnsProvider> for DnsProviderDto {
    fn from(p: DnsProvider) -> Self {
        match p {
            DnsProvider::Router => Self::Router,
            DnsProvider::Cloudflare => Self::Cloudflare,
            DnsProvider::Google => Self::Google,
            DnsProvider::Custom => Self::Custom,
        }
    }
}

impl From<DnsProviderDto> for DnsProvider {
    fn from(p: DnsProviderDto) -> Self {
        match p {
            DnsProviderDto::Router => Self::Router,
            DnsProviderDto::Cloudflare => Self::Cloudflare,
            DnsProviderDto::Google => Self::Google,
            DnsProviderDto::Custom => Self::Custom,
        }
    }
}

/// The DNS group's state.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DnsDto {
    pub provider: DnsProviderDto,
    /// Servers LarOS set; empty for `router`.
    pub servers: Vec<String>,
    /// Servers the machine asks now, from every connection.
    pub in_use: Vec<String>,
}

impl From<DnsStatus> for DnsDto {
    fn from(s: DnsStatus) -> Self {
        Self {
            provider: s.choice.provider().into(),
            servers: s.choice.servers().iter().map(ToString::to_string).collect(),
            in_use: s.in_use.iter().map(ToString::to_string).collect(),
        }
    }
}

/// Body of `PUT /dns`. `servers` is read only for `custom`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DnsInputDto {
    pub provider: DnsProviderDto,
    #[serde(default)]
    pub servers: Vec<String>,
}

async fn read(State(state): State<DnsState>) -> Result<Json<DnsDto>, ApiError> {
    Ok(Json(state.get.execute().await?.into()))
}

/// Tests every server before saving: 409 `dns_server_not_answering` changes nothing.
async fn write(
    State(state): State<DnsState>,
    body: Result<Json<DnsInputDto>, JsonRejection>,
) -> Result<Json<DnsDto>, ApiError> {
    let Json(input) = body?;
    let mut servers = Vec::with_capacity(input.servers.len());
    for raw in &input.servers {
        let ip: IpAddr = raw.trim().parse().map_err(|_| {
            lar_domain::DomainError::invalid("dns_server_invalid", format!("{raw} is not an IP address"))
                .with("server", raw.trim())
        })?;
        servers.push(ip);
    }
    let choice = DnsChoice::new(input.provider.into(), &servers)?;
    Ok(Json(state.set.execute(choice).await?.into()))
}
