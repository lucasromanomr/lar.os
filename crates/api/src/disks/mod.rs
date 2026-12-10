mod dismiss_alert;
mod health;
mod list;
mod list_alerts;
mod mount;
mod unmount;

use std::time::{SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::routing::{get, post};
use lar_application::disks::{
    DismissDiskAlert, GetDiskHealth, ListDiskAlerts, ListDisks, MountPartition, UnmountPartition,
};
use lar_domain::disks::{Health, HealthIssue, HealthStatus};
use serde::Serialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

pub use list::{DiskListDto, PartitionDto, PhysicalDiskDto, TransportDto};
pub use list_alerts::DiskAlertDto;
pub use mount::MountedDto;

/// Use cases of the disks feature.
#[derive(Debug, Clone)]
pub struct DisksState {
    pub list: ListDisks,
    pub health: GetDiskHealth,
    pub mount: MountPartition,
    pub unmount: UnmountPartition,
    pub list_alerts: ListDiskAlerts,
    pub dismiss_alert: DismissDiskAlert,
}

/// Routes under `/api/v1/disks`.
pub fn routes(state: DisksState) -> Router {
    Router::new()
        .route("/", get(list::handle))
        .route("/alerts", get(list_alerts::handle))
        .route("/alerts/{id}/dismiss", post(dismiss_alert::handle))
        .route("/{name}/health", get(health::handle))
        .route("/{name}/mount", post(mount::handle))
        .route("/{name}/unmount", post(unmount::handle))
        .with_state(state)
}

#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum HealthStatusDto {
    Healthy,
    Unknown,
    Warning,
    Failing,
}

impl From<HealthStatus> for HealthStatusDto {
    fn from(s: HealthStatus) -> Self {
        match s {
            HealthStatus::Healthy => Self::Healthy,
            HealthStatus::Unknown => Self::Unknown,
            HealthStatus::Warning => Self::Warning,
            HealthStatus::Failing => Self::Failing,
        }
    }
}

/// One reason behind a status. `code` is stable and translated by the UI.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HealthIssueDto {
    pub code: String,
    pub severity: HealthStatusDto,
    /// The counter, percentage or temperature behind the issue, when there is one.
    #[ts(type = "number | null")]
    pub value: Option<u64>,
    /// Attribute name, for `attribute_failing`.
    pub name: Option<String>,
}

impl From<HealthIssue> for HealthIssueDto {
    fn from(i: HealthIssue) -> Self {
        let (value, name) = match &i {
            HealthIssue::ReallocatedSectors(n)
            | HealthIssue::PendingSectors(n)
            | HealthIssue::OfflineUncorrectable(n)
            | HealthIssue::MediaErrors(n) => (Some(*n), None),
            HealthIssue::HighTemperature(t) => (u64::try_from(*t).ok(), None),
            HealthIssue::NvmeCriticalWarning(v) | HealthIssue::LowSpare(v) | HealthIssue::WornOut(v) => {
                (Some(u64::from(*v)), None)
            }
            HealthIssue::AttributeFailing(n) => (None, Some(n.clone())),
            _ => (None, None),
        };
        Self {
            code: i.code().to_owned(),
            severity: i.severity().into(),
            value,
            name,
        }
    }
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HealthAttributeDto {
    pub name: String,
    #[ts(type = "number")]
    pub value: u64,
}

/// Health of one disk: `GET /api/v1/disks/{name}/health` and inside the list.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiskHealthDto {
    pub status: HealthStatusDto,
    pub temperature_celsius: Option<i32>,
    #[ts(type = "number | null")]
    pub power_on_hours: Option<u64>,
    pub attributes: Vec<HealthAttributeDto>,
    pub issues: Vec<HealthIssueDto>,
}

impl From<Health> for DiskHealthDto {
    fn from(h: Health) -> Self {
        Self {
            status: h.status.into(),
            temperature_celsius: h.temperature_celsius,
            power_on_hours: h.power_on_hours,
            attributes: h
                .attributes
                .into_iter()
                .map(|a| HealthAttributeDto {
                    name: a.name.to_owned(),
                    value: a.value,
                })
                .collect(),
            issues: h.issues.into_iter().map(Into::into).collect(),
        }
    }
}

/// Whole seconds in UTC; times before 1970 clamp to the epoch.
fn rfc3339(t: SystemTime) -> String {
    let secs = t
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    OffsetDateTime::from_unix_timestamp(secs)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_owned())
}
