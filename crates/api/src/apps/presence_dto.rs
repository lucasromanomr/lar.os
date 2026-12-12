//! DTOs of app presence: what each app icon shows, and the ghosts of apps
//! being installed.

use lar_application::apps::{PresenceChange, PresenceEntry, PresenceOverview};
use lar_domain::apps::AppPresence;
use serde::Serialize;
use ts_rs::TS;

use super::jobs::{JobKindDto, JobPhaseDto};

/// One word for what an app is doing; see `docs/features/apps.md`.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PresenceDto {
    Installing,
    Updating,
    Reconfiguring,
    Removing,
    Running,
    Preparing,
    Unavailable,
    Stopped,
    Restarting,
    Partial,
    Error,
    Unknown,
}

impl From<AppPresence> for PresenceDto {
    fn from(p: AppPresence) -> Self {
        match p {
            AppPresence::Installing => Self::Installing,
            AppPresence::Updating => Self::Updating,
            AppPresence::Reconfiguring => Self::Reconfiguring,
            AppPresence::Removing => Self::Removing,
            AppPresence::Running => Self::Running,
            AppPresence::Preparing => Self::Preparing,
            AppPresence::Unavailable => Self::Unavailable,
            AppPresence::Stopped => Self::Stopped,
            AppPresence::Restarting => Self::Restarting,
            AppPresence::Partial => Self::Partial,
            AppPresence::Error => Self::Error,
            AppPresence::Unknown => Self::Unknown,
        }
    }
}

/// One app icon: an installed app, or a `ghost` of one being installed.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppPresenceDto {
    pub app_id: String,
    /// The name to show (the user's own when set; the store's for a ghost).
    pub app_name: String,
    /// The icon URL to show, when there is one.
    pub app_icon: Option<String>,
    pub presence: PresenceDto,
    /// Not installed yet: draw it dimmed, with the progress bar.
    pub ghost: bool,
    /// The running job's progress, from 0 to 1; `null` without a job.
    pub progress: Option<f32>,
    /// The running job, to open its log.
    #[ts(type = "number | null")]
    pub job_id: Option<u64>,
    pub job_kind: Option<JobKindDto>,
    pub job_phase: Option<JobPhaseDto>,
}

impl From<PresenceEntry> for AppPresenceDto {
    fn from(e: PresenceEntry) -> Self {
        Self {
            app_id: e.app_id.to_string(),
            app_name: e.label.name,
            app_icon: e.label.icon,
            presence: e.presence.into(),
            ghost: e.ghost,
            progress: e.job.as_ref().map(|j| j.progress),
            job_id: e.job.as_ref().map(|j| j.id.0),
            job_kind: e.job.as_ref().map(|j| j.kind.into()),
            job_phase: e.job.as_ref().map(|j| j.phase.into()),
        }
    }
}

/// Body of `GET /api/v1/apps/presence`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PresenceOverviewDto {
    /// `false` when Docker could not be reached; installed apps then read `unknown`.
    pub docker_available: bool,
    /// Installed apps, then ghosts of apps being installed.
    pub apps: Vec<AppPresenceDto>,
}

impl From<PresenceOverview> for PresenceOverviewDto {
    fn from(o: PresenceOverview) -> Self {
        Self {
            docker_available: o.docker_available,
            apps: o.apps.into_iter().map(Into::into).collect(),
        }
    }
}

/// Data of a `presence` event: app `appId` now shows `entry`, or its icon
/// goes when `entry` is `null` (a failed install, a finished removal).
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PresenceEventDto {
    pub app_id: String,
    pub entry: Option<AppPresenceDto>,
}

impl From<PresenceChange> for PresenceEventDto {
    fn from(c: PresenceChange) -> Self {
        Self {
            app_id: c.app_id.to_string(),
            entry: c.entry.map(Into::into),
        }
    }
}
