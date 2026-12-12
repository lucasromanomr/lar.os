//! Read-only fields of the installed app's Compose file.

use lar_domain::apps::{ServiceDefaults, ServiceNetwork};
use serde::Serialize;
use ts_rs::TS;

use super::settings_dto::RestartPolicyDto;

/// Network category without user-defined network or container names.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ServiceNetworkDto {
    /// Implicit project network.
    Default,
    /// Explicit list of networks.
    Custom,
    /// Direct host networking.
    Host,
    /// No networking.
    None,
    /// Docker bridge.
    Bridge,
    /// Another explicit mode.
    OtherMode,
}

/// A bind from the app's existing list of host folders.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceBindDto {
    /// Index into the settings response's binds.
    pub index: usize,
    /// Whether the file itself mounts this folder read-only.
    pub read_only: bool,
}

/// Service defaults before applying the user's settings.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceDefaultsDto {
    pub service: String,
    pub restart: Option<RestartPolicyDto>,
    /// Literal size as declared in the file.
    pub memory: Option<String>,
    pub network: ServiceNetworkDto,
    /// Names only.
    pub env: Vec<String>,
    /// Keys only.
    pub labels: Vec<String>,
    pub binds: Vec<ServiceBindDto>,
    // Original Docker tag, or null for services without an editable image.
    pub image_tag: Option<String>,
}

impl From<ServiceDefaults> for ServiceDefaultsDto {
    fn from(s: ServiceDefaults) -> Self {
        Self {
            service: s.service,
            image_tag: s.image_tag,
            restart: s.restart.map(Into::into),
            memory: s.memory,
            network: match s.network {
                ServiceNetwork::Default => ServiceNetworkDto::Default,
                ServiceNetwork::Custom => ServiceNetworkDto::Custom,
                ServiceNetwork::Host => ServiceNetworkDto::Host,
                ServiceNetwork::None => ServiceNetworkDto::None,
                ServiceNetwork::Bridge => ServiceNetworkDto::Bridge,
                ServiceNetwork::OtherMode => ServiceNetworkDto::OtherMode,
            },
            env: s.env,
            labels: s.labels,
            binds: s
                .binds
                .into_iter()
                .map(|(index, read_only)| ServiceBindDto { index, read_only })
                .collect(),
        }
    }
}
