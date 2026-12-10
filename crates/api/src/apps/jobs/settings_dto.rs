//! DTOs of an app's settings.

use lar_application::apps::AppSettingsView;
use lar_domain::apps::{AppNetwork, AppSettings, GpuMode, ImagePolicy, RestartPolicy};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// When Docker restarts the app's containers; `file` keeps what the app's file says.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum RestartPolicyDto {
    File,
    No,
    Always,
    UnlessStopped,
    OnFailure,
}

/// Which network the app uses.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AppNetworkDto {
    /// The app's own network, as its file says.
    Default,
    /// The server's network; ports are not published.
    Host,
    /// The app's network plus `lar-shared`, which other apps can join.
    Shared,
}

/// Whether the app gets the server's GPU: `auto` adds what `GET /gpu` finds.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GpuModeDto {
    None,
    Auto,
}

/// How the app follows its image tags: `follow` runs what the tag points to
/// after each update; `pinned` keeps the exact builds running when it was set.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ImagePolicyDto {
    Follow,
    Pinned,
}

/// An app's settings.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppSettingsDto {
    pub auto_update: bool,
    pub restart: RestartPolicyDto,
    /// `null` keeps what the app's file says.
    pub memory_mib: Option<u32>,
    /// Host folders mounted read only; a subset of `binds`.
    pub read_only: Vec<String>,
    pub network: AppNetworkDto,
    pub gpu: GpuModeDto,
    pub image_policy: ImagePolicyDto,
    /// Host folders the app mounts.
    pub binds: Vec<String>,
}

/// Body of `PATCH /api/v1/apps/{id}/settings`: only the fields to change.
#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppSettingsPatch {
    #[ts(optional)]
    pub auto_update: Option<bool>,
    #[ts(optional)]
    pub restart: Option<RestartPolicyDto>,
    /// `0` removes the limit set here, going back to the app's own.
    #[ts(optional)]
    pub memory_mib: Option<u32>,
    #[ts(optional)]
    pub read_only: Option<Vec<String>>,
    #[ts(optional)]
    pub network: Option<AppNetworkDto>,
    #[ts(optional)]
    pub gpu: Option<GpuModeDto>,
    #[ts(optional)]
    pub image_policy: Option<ImagePolicyDto>,
}

impl AppSettingsPatch {
    /// `current` with the sent fields replaced.
    pub fn apply(self, current: AppSettings) -> AppSettings {
        AppSettings {
            auto_update: self.auto_update.unwrap_or(current.auto_update),
            restart: self.restart.map_or(current.restart, RestartPolicyDto::policy),
            memory_mib: self
                .memory_mib
                .map_or(current.memory_mib, |m| (m > 0).then_some(m)),
            read_only: self.read_only.unwrap_or(current.read_only),
            network: self.network.map_or(current.network, AppNetwork::from),
            gpu: self.gpu.map_or(current.gpu, |g| match g {
                GpuModeDto::None => GpuMode::None,
                GpuModeDto::Auto => GpuMode::Auto,
            }),
            // Pinning keeps the pins already made; the use case makes them otherwise.
            image_policy: match (self.image_policy, current.image_policy) {
                (None, policy) => policy,
                (Some(ImagePolicyDto::Follow), _) => ImagePolicy::Follow,
                (Some(ImagePolicyDto::Pinned), ImagePolicy::Follow) => {
                    ImagePolicy::Pinned(Default::default())
                }
                (Some(ImagePolicyDto::Pinned), pinned) => pinned,
            },
        }
    }
}

impl From<AppSettingsView> for AppSettingsDto {
    fn from(v: AppSettingsView) -> Self {
        let s = v.settings;
        Self {
            auto_update: s.auto_update,
            restart: s.restart.map_or(RestartPolicyDto::File, RestartPolicyDto::from),
            memory_mib: s.memory_mib,
            read_only: s.read_only,
            network: s.network.into(),
            gpu: match s.gpu {
                GpuMode::None => GpuModeDto::None,
                GpuMode::Auto => GpuModeDto::Auto,
            },
            image_policy: if s.image_policy.is_pinned() {
                ImagePolicyDto::Pinned
            } else {
                ImagePolicyDto::Follow
            },
            binds: v.binds,
        }
    }
}

impl RestartPolicyDto {
    /// The policy to set; `None` for `file`.
    fn policy(self) -> Option<RestartPolicy> {
        match self {
            Self::File => None,
            Self::No => Some(RestartPolicy::No),
            Self::Always => Some(RestartPolicy::Always),
            Self::UnlessStopped => Some(RestartPolicy::UnlessStopped),
            Self::OnFailure => Some(RestartPolicy::OnFailure),
        }
    }
}

impl From<RestartPolicy> for RestartPolicyDto {
    fn from(p: RestartPolicy) -> Self {
        match p {
            RestartPolicy::No => Self::No,
            RestartPolicy::Always => Self::Always,
            RestartPolicy::UnlessStopped => Self::UnlessStopped,
            RestartPolicy::OnFailure => Self::OnFailure,
        }
    }
}

impl From<AppNetworkDto> for AppNetwork {
    fn from(n: AppNetworkDto) -> Self {
        match n {
            AppNetworkDto::Default => Self::Default,
            AppNetworkDto::Host => Self::Host,
            AppNetworkDto::Shared => Self::Shared,
        }
    }
}

impl From<AppNetwork> for AppNetworkDto {
    fn from(n: AppNetwork) -> Self {
        match n {
            AppNetwork::Default => Self::Default,
            AppNetwork::Host => Self::Host,
            AppNetwork::Shared => Self::Shared,
        }
    }
}
