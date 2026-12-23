//! DTOs shared by the apps handlers.

use std::time::{SystemTime, UNIX_EPOCH};

use lar_application::apps::AppView;
use lar_domain::apps::{AppContainer, AppSource, AppStatus, ContainerState, PublishedPort};
use serde::Serialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

use super::PresenceDto;

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AppStatusDto {
    Running,
    Stopped,
    Restarting,
    Partial,
    Missing,
    Unknown,
}

impl From<AppStatus> for AppStatusDto {
    fn from(s: AppStatus) -> Self {
        match s {
            AppStatus::Running => Self::Running,
            AppStatus::Stopped => Self::Stopped,
            AppStatus::Restarting => Self::Restarting,
            AppStatus::Partial => Self::Partial,
            AppStatus::Missing => Self::Missing,
            AppStatus::Unknown => Self::Unknown,
        }
    }
}

/// Where an app came from: `{ "kind": "store", "storeId": "jellyfin" }`.
#[derive(Debug, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum AppSourceDto {
    Store { store_id: String },
    Custom,
    Imported { from: String },
}

impl From<AppSource> for AppSourceDto {
    fn from(s: AppSource) -> Self {
        match s {
            AppSource::Store { store_id } => Self::Store { store_id },
            AppSource::Custom => Self::Custom,
            AppSource::Imported { from } => Self::Imported { from },
        }
    }
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ContainerStateDto {
    Created,
    Running,
    Paused,
    Restarting,
    Exited,
    Removing,
    Dead,
}

impl From<ContainerState> for ContainerStateDto {
    fn from(s: ContainerState) -> Self {
        match s {
            ContainerState::Created => Self::Created,
            ContainerState::Running => Self::Running,
            ContainerState::Paused => Self::Paused,
            ContainerState::Restarting => Self::Restarting,
            ContainerState::Exited => Self::Exited,
            ContainerState::Removing => Self::Removing,
            ContainerState::Dead => Self::Dead,
        }
    }
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PortDto {
    pub host_port: u16,
    pub container_port: u16,
    pub protocol: String,
}

impl From<PublishedPort> for PortDto {
    fn from(p: PublishedPort) -> Self {
        Self {
            host_port: p.host_port,
            container_port: p.container_port,
            protocol: p.protocol,
        }
    }
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ContainerDto {
    pub id: String,
    pub name: String,
    pub project: Option<String>,
    pub service: Option<String>,
    pub image: String,
    pub state: ContainerStateDto,
    pub status: String,
    pub ports: Vec<PortDto>,
}

impl From<AppContainer> for ContainerDto {
    fn from(c: AppContainer) -> Self {
        Self {
            id: c.id,
            name: c.name,
            project: c.project,
            service: c.service,
            image: c.image,
            state: c.state.into(),
            status: c.status,
            ports: c.ports.into_iter().map(Into::into).collect(),
        }
    }
}

/// How an app can be opened from a public LarOS name.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PublicAppAccessDto {
    /// LarOS serves the app with frame headers for the chosen LarOS name.
    Automatic,
    /// The automatic host accepts frames only from a different LarOS name.
    AutomaticTab,
    /// The app keeps its own frame policy.
    Publication,
    /// The tunnel cannot reach the app on a public name.
    Unavailable,
}

/// The LarOS address to display in the details of an app the requester can see.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppPublicAddressDto {
    /// The hostname associated with the app in LarOS.
    pub hostname: String,
    /// Whether the name comes from an explicit publication.
    pub published: bool,
}

/// An installed app with its live state.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppDto {
    pub id: String,
    /// The name the user chose, or the app's own.
    pub name: String,
    /// The icon the user chose, or the app's own.
    pub icon: Option<String>,
    /// Whether `name` is the user's choice.
    pub custom_name: bool,
    /// Whether `icon` is the user's choice.
    pub custom_icon: bool,
    /// The app's page opens in a LarOS window instead of a browser tab.
    pub open_in_window: bool,
    pub web_port: Option<u16>,
    /// Public name available to this request through the LarOS tunnel.
    pub public_host: Option<String>,
    /// Only present for requests through an HTTPS LarOS publication.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub public_access: Option<PublicAppAccessDto>,
    /// The display address for an authenticated request that selected this app and asked for its address.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub display_address: Option<AppPublicAddressDto>,
    pub web_path: String,
    /// How the web page is opened: `http` (most apps) or `https`.
    #[ts(type = "\"http\" | \"https\"")]
    pub web_scheme: &'static str,
    pub source: AppSourceDto,
    pub version: Option<String>,
    /// RFC 3339, UTC.
    pub installed_at: String,
    pub status: AppStatusDto,
    /// What the app's icon shows: its running job, else its state.
    pub presence: PresenceDto,
    /// The running job's progress, from 0 to 1; `null` without a job.
    pub progress: Option<f32>,
    pub containers: Vec<ContainerDto>,
}

impl From<AppView> for AppDto {
    fn from(v: AppView) -> Self {
        let a = v.app;
        Self {
            id: a.id.to_string(),
            name: a.name,
            icon: a.icon,
            custom_name: v.custom_name,
            custom_icon: v.custom_icon,
            open_in_window: v.open_in_window,
            web_port: a.web_port,
            public_host: None,
            public_access: None,
            display_address: None,
            web_path: a.web_path,
            web_scheme: a.web_scheme.as_str(),
            source: a.source.into(),
            version: a.version,
            installed_at: rfc3339(a.installed_at),
            status: v.status.into(),
            presence: v.presence.into(),
            progress: v.job.map(|j| j.progress),
            containers: v.containers.into_iter().map(Into::into).collect(),
        }
    }
}

/// Whole seconds in UTC; times outside 1970..9999 clamp to the epoch.
pub(crate) fn rfc3339(t: SystemTime) -> String {
    let secs = t
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    OffsetDateTime::from_unix_timestamp(secs)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_owned())
}
