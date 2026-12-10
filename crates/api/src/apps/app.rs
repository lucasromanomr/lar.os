use lar_domain::apps::{
    AppRecord, Container, ContainerState, ContainerStats, InstallStatus, InstalledApp, PortBinding, RunState,
};
use lar_domain::store::PortProtocol;
use serde::Serialize;
use ts_rs::TS;

/// An installed app, as `GET /api/v1/apps` lists it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstalledAppDto {
    pub id: String,
    pub name: String,
    pub icon: String,
    /// Host port of the web page; open `http://<host>:<webPort><webPath>`.
    pub web_port: Option<u16>,
    pub web_path: String,
    pub version: String,
    pub status: InstallStatusDto,
    /// Why the last install or update failed.
    pub message: Option<String>,
    pub state: RunStateDto,
    pub cpu_percent: f32,
    #[ts(type = "number")]
    pub memory_bytes: u64,
    pub containers: Vec<ContainerDto>,
}

/// Progress of an install or update: `GET /api/v1/apps/{id}/status` and each `status` event.
#[derive(Debug, Serialize, TS, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppStatusDto {
    pub id: String,
    pub status: InstallStatusDto,
    pub message: Option<String>,
    pub web_port: Option<u16>,
    pub web_path: String,
}

#[derive(Debug, Clone, Copy, Serialize, TS, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum InstallStatusDto {
    Pulling,
    Starting,
    Ready,
    Failed,
}

#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RunStateDto {
    Running,
    Partial,
    Stopped,
    Missing,
}

/// A Docker container. `cpuPercent` and `memoryBytes` are set for running
/// containers in the loose-container list only.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ContainerDto {
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: ContainerStateDto,
    /// Docker's own words, such as "Up 2 hours".
    pub status: String,
    pub project: Option<String>,
    pub service: Option<String>,
    pub ports: Vec<PortDto>,
    /// RFC 3339 UTC.
    pub created: String,
    pub cpu_percent: Option<f32>,
    #[ts(type = "number | null")]
    pub memory_bytes: Option<u64>,
}

#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ContainerStateDto {
    Created,
    Running,
    Paused,
    Restarting,
    Exited,
    Dead,
    Other,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PortDto {
    pub host_port: u16,
    pub container_port: u16,
    /// `tcp` or `udp`.
    pub protocol: String,
}

impl From<&InstallStatus> for InstallStatusDto {
    fn from(s: &InstallStatus) -> Self {
        match s {
            InstallStatus::Pulling => Self::Pulling,
            InstallStatus::Starting => Self::Starting,
            InstallStatus::Ready => Self::Ready,
            InstallStatus::Failed(_) => Self::Failed,
        }
    }
}

fn failure(s: &InstallStatus) -> Option<String> {
    match s {
        InstallStatus::Failed(reason) => Some(reason.clone()),
        _ => None,
    }
}

impl From<AppRecord> for AppStatusDto {
    fn from(r: AppRecord) -> Self {
        Self {
            id: r.id.as_str().to_owned(),
            status: (&r.status).into(),
            message: failure(&r.status),
            web_port: r.web_port,
            web_path: r.web_path,
        }
    }
}

impl From<RunState> for RunStateDto {
    fn from(s: RunState) -> Self {
        match s {
            RunState::Running => Self::Running,
            RunState::Partial => Self::Partial,
            RunState::Stopped => Self::Stopped,
            RunState::Missing => Self::Missing,
        }
    }
}

impl From<ContainerState> for ContainerStateDto {
    fn from(s: ContainerState) -> Self {
        match s {
            ContainerState::Created => Self::Created,
            ContainerState::Running => Self::Running,
            ContainerState::Paused => Self::Paused,
            ContainerState::Restarting => Self::Restarting,
            ContainerState::Exited => Self::Exited,
            ContainerState::Dead => Self::Dead,
            ContainerState::Other => Self::Other,
        }
    }
}

impl From<PortBinding> for PortDto {
    fn from(p: PortBinding) -> Self {
        Self {
            host_port: p.host_port,
            container_port: p.container_port,
            protocol: match p.protocol {
                PortProtocol::Tcp => "tcp".into(),
                PortProtocol::Udp => "udp".into(),
            },
        }
    }
}

impl ContainerDto {
    pub fn new(c: Container, stats: Option<ContainerStats>) -> Self {
        Self {
            id: c.id.as_str().to_owned(),
            name: c.name,
            image: c.image,
            state: c.state.into(),
            status: c.status,
            project: c.project,
            service: c.service,
            ports: c.ports.into_iter().map(Into::into).collect(),
            created: super::rfc3339(c.created),
            cpu_percent: stats.map(|s| s.cpu_percent),
            memory_bytes: stats.map(|s| s.memory_bytes),
        }
    }
}

impl From<InstalledApp> for InstalledAppDto {
    fn from(a: InstalledApp) -> Self {
        let r = a.record;
        Self {
            id: r.id.as_str().to_owned(),
            status: (&r.status).into(),
            message: failure(&r.status),
            name: r.name,
            icon: r.icon,
            web_port: r.web_port,
            web_path: r.web_path,
            version: r.version,
            state: a.state.into(),
            cpu_percent: a.cpu_percent,
            memory_bytes: a.memory_bytes,
            containers: a
                .containers
                .into_iter()
                .map(|c| ContainerDto::new(c, None))
                .collect(),
        }
    }
}
