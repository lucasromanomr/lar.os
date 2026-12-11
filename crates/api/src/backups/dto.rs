//! What the backups routes answer, and the settings they take.

use std::time::SystemTime;

use lar_application::backups::{BackupsOverview, PlanOverview, RestoreState, RestoreStatus};
use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::backups::{
    AppSelection, BackupRun, ItemOutcome, ItemResult, PlanSettings, Retention, RunState, Snapshot, Subject,
};
use lar_domain::files::RelativePath;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

use super::schedule_dto::{BackupScheduleDto, RestoreTestDto};

pub(super) fn rfc3339(t: SystemTime) -> String {
    OffsetDateTime::from(t).format(&Rfc3339).unwrap_or_default()
}

/// What the Backups page opens with.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BackupsDto {
    /// restic is installed; without it nothing can run.
    pub available: bool,
    /// A run or restore is going on.
    pub busy: bool,
    pub plans: Vec<PlanDto>,
    /// The last restore since LarOS started.
    pub restore: Option<RestoreDto>,
    /// The plan whose restore test is running.
    #[ts(type = "number | null")]
    pub testing_plan_id: Option<i64>,
}

impl From<BackupsOverview> for BackupsDto {
    fn from(o: BackupsOverview) -> Self {
        Self {
            available: o.available,
            busy: o.busy,
            plans: o.plans.into_iter().map(PlanDto::from).collect(),
            restore: o.restore.map(RestoreDto::from),
            testing_plan_id: o.testing.map(|p| p.0),
        }
    }
}

/// How many copies of each item are kept.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RetentionDto {
    pub last: u16,
    pub daily: u16,
    pub weekly: u16,
    pub monthly: u16,
}

/// What a plan copies and keeps (all of a plan but its folder and password).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlanSettingsDto {
    pub name: String,
    /// Copy the LarOS settings.
    pub system: bool,
    /// Copy every installed app; `apps` is ignored then.
    pub all_apps: bool,
    pub apps: Vec<String>,
    /// Folders of Files copied as items of their own.
    pub folders: Vec<String>,
    pub retention: RetentionDto,
    /// Stop a running app while its data is copied.
    pub stop_apps: bool,
    pub schedule: BackupScheduleDto,
    /// Test once a month that the copies can be restored.
    pub restore_test: bool,
}

impl PlanSettingsDto {
    pub(super) fn parse(self) -> Result<PlanSettings, DomainError> {
        let r = self.retention;
        Ok(PlanSettings {
            name: self.name,
            system: self.system,
            apps: if self.all_apps {
                AppSelection::All
            } else {
                AppSelection::Only(
                    self.apps
                        .iter()
                        .map(|a| AppId::parse(a))
                        .collect::<Result<_, _>>()?,
                )
            },
            folders: self
                .folders
                .iter()
                .map(|f| RelativePath::parse(f))
                .collect::<Result<_, _>>()?,
            retention: Retention::new(r.last, r.daily, r.weekly, r.monthly)?,
            stop_apps: self.stop_apps,
            schedule: self.schedule.parse()?,
            restore_test: self.restore_test,
        })
    }
}

impl From<PlanSettings> for PlanSettingsDto {
    fn from(s: PlanSettings) -> Self {
        let (all_apps, apps) = match s.apps {
            AppSelection::All => (true, Vec::new()),
            AppSelection::Only(ids) => (false, ids.iter().map(|i| i.as_str().to_owned()).collect()),
        };
        let r = s.retention;
        Self {
            name: s.name,
            system: s.system,
            all_apps,
            apps,
            folders: s.folders.iter().map(ToString::to_string).collect(),
            retention: RetentionDto {
                last: r.last,
                daily: r.daily,
                weekly: r.weekly,
                monthly: r.monthly,
            },
            stop_apps: s.stop_apps,
            schedule: s.schedule.into(),
            restore_test: s.restore_test,
        }
    }
}

/// A saved plan. Its password is never sent.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlanDto {
    #[ts(type = "number")]
    pub id: i64,
    /// The folder of Files holding the copies.
    pub folder: String,
    pub settings: PlanSettingsDto,
    /// RFC 3339, UTC.
    pub created_at: String,
    pub last_run: Option<RunDto>,
    /// When the schedule runs it next (RFC 3339); absent when off.
    pub next_run: Option<String>,
    pub last_test: Option<RestoreTestDto>,
}

impl From<PlanOverview> for PlanDto {
    fn from(o: PlanOverview) -> Self {
        Self {
            id: o.plan.id.0,
            folder: o.plan.folder.to_string(),
            created_at: rfc3339(o.plan.created_at),
            last_test: o.plan.last_test.map(RestoreTestDto::from),
            settings: o.plan.settings.into(),
            last_run: o.last_run.map(RunDto::from),
            next_run: o.next_run.map(rfc3339),
        }
    }
}

/// Kind of item a snapshot or run result is about.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SubjectKindDto {
    System,
    App,
    Folder,
}

/// An item: the settings, an app (by id) or a folder (by path).
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SubjectDto {
    pub kind: SubjectKindDto,
    /// The app id or folder path; empty for the settings.
    pub name: String,
}

impl From<&Subject> for SubjectDto {
    fn from(s: &Subject) -> Self {
        let (kind, name) = match s {
            Subject::System => (SubjectKindDto::System, String::new()),
            Subject::App(id) => (SubjectKindDto::App, id.as_str().to_owned()),
            Subject::Folder(p) => (SubjectKindDto::Folder, p.to_string()),
        };
        Self { kind, name }
    }
}

/// Where a run stands.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RunStateDto {
    Running,
    Done,
    Failed,
    Interrupted,
}

/// One item of a run.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ItemDto {
    pub subject: SubjectDto,
    pub ok: bool,
    /// Error code when it failed (`errors.<code>` in the UI).
    pub code: Option<String>,
    pub snapshot: Option<String>,
    #[ts(type = "number")]
    pub added_bytes: u64,
    /// Paths the item uses that were left out.
    pub skipped: Vec<String>,
}

impl From<ItemResult> for ItemDto {
    fn from(i: ItemResult) -> Self {
        let (ok, code, snapshot, added_bytes) = match i.outcome {
            ItemOutcome::Done {
                snapshot,
                added_bytes,
            } => (true, None, Some(snapshot.to_string()), added_bytes),
            ItemOutcome::Failed { code } => (false, Some(code), None, 0),
        };
        Self {
            subject: (&i.subject).into(),
            ok,
            code,
            snapshot,
            added_bytes,
            skipped: i.skipped,
        }
    }
}

/// One run of a plan.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RunDto {
    #[ts(type = "number")]
    pub id: i64,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub state: RunStateDto,
    #[ts(type = "number")]
    pub added_bytes: u64,
    pub items: Vec<ItemDto>,
}

impl From<BackupRun> for RunDto {
    fn from(r: BackupRun) -> Self {
        Self {
            id: r.id.0,
            started_at: rfc3339(r.started_at),
            finished_at: r.finished_at.map(rfc3339),
            state: match r.state {
                RunState::Running => RunStateDto::Running,
                RunState::Done => RunStateDto::Done,
                RunState::Failed => RunStateDto::Failed,
                RunState::Interrupted => RunStateDto::Interrupted,
            },
            added_bytes: r.added_bytes(),
            items: r.items.into_iter().map(ItemDto::from).collect(),
        }
    }
}

/// One copy in a repository.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SnapshotDto {
    pub id: String,
    pub subject: SubjectDto,
    pub time: String,
    pub paths: Vec<String>,
    /// Size of the copied files; restic 0.17 and later report it.
    #[ts(type = "number | null")]
    pub size_bytes: Option<u64>,
}

impl From<Snapshot> for SnapshotDto {
    fn from(s: Snapshot) -> Self {
        Self {
            id: s.id.to_string(),
            subject: (&s.subject).into(),
            time: rfc3339(s.time),
            paths: s.paths,
            size_bytes: s.size_bytes,
        }
    }
}

/// Where a restore stands.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RestoreStateDto {
    Running,
    Done,
    Failed,
}

/// A restore and its outcome.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RestoreDto {
    /// The saved plan, absent when restoring through recovery mode.
    #[ts(type = "number | null")]
    pub plan_id: Option<i64>,
    pub snapshot: String,
    pub subject: SubjectDto,
    /// The folder of Files it goes to; absent for an app restored in place.
    pub folder: Option<String>,
    /// A database in the private cache to apply with the offline CLI.
    pub settings_file: Option<String>,
    pub started_at: String,
    pub state: RestoreStateDto,
    pub code: Option<String>,
}

impl From<RestoreStatus> for RestoreDto {
    fn from(r: RestoreStatus) -> Self {
        let (state, code) = match r.state {
            RestoreState::Running => (RestoreStateDto::Running, None),
            RestoreState::Done => (RestoreStateDto::Done, None),
            RestoreState::Failed { code } => (RestoreStateDto::Failed, Some(code)),
        };
        Self {
            plan_id: r.plan.map(|id| id.0),
            snapshot: r.snapshot.to_string(),
            subject: (&r.subject).into(),
            folder: r.folder,
            settings_file: r.settings_file,
            started_at: rfc3339(r.started_at),
            state,
            code,
        }
    }
}
