//! A `backups_plans` row and its conversion to a plan.

use std::time::{Duration, SystemTime};

use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::backups::{
    AppSelection, BackupPassword, BackupPlan, BackupProfile, BackupRepeat, BackupSchedule, PlanId,
    PlanSettings, RestoreTest, Retention, Subject, TestOutcome,
};
use lar_domain::files::RelativePath;
use lar_domain::power::{TimeOfDay, parse_weekday, weekday_name};

/// The columns every query reads, as a literal so queries stay static strings.
macro_rules! columns {
    () => {
        "id, name, folder, password, system, apps_all, apps, folders, \
         keep_last, keep_daily, keep_weekly, keep_monthly, stop_apps, created_at, \
         schedule_enabled, schedule_weekday, schedule_minute, restore_test, schedule_since, \
         test_at, test_code, test_restored, test_stale, profile"
    };
}
pub(super) use columns;

#[derive(sqlx::FromRow)]
pub(super) struct Row {
    profile: String,
    id: i64,
    name: String,
    folder: String,
    password: String,
    system: bool,
    apps_all: bool,
    apps: String,
    folders: String,
    keep_last: i64,
    keep_daily: i64,
    keep_weekly: i64,
    keep_monthly: i64,
    stop_apps: bool,
    created_at: i64,
    schedule_enabled: bool,
    schedule_weekday: Option<String>,
    schedule_minute: i64,
    restore_test: bool,
    schedule_since: i64,
    test_at: Option<i64>,
    test_code: Option<String>,
    test_restored: Option<String>,
    test_stale: Option<String>,
}

fn stored(e: impl std::fmt::Display) -> DomainError {
    DomainError::external("stored backup plan", e)
}

fn count(n: i64) -> Result<u16, DomainError> {
    u16::try_from(n).map_err(stored)
}

pub(super) fn time_of(secs: i64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).unwrap_or(0))
}

/// Seconds since the epoch, as stored.
pub(super) fn secs(t: SystemTime) -> i64 {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

impl Row {
    fn apps(&self) -> Result<AppSelection, DomainError> {
        if self.apps_all {
            return Ok(AppSelection::All);
        }
        let apps: Vec<String> = serde_json::from_str(&self.apps).map_err(stored)?;
        let ids = apps.iter().map(|a| AppId::parse(a)).collect::<Result<_, _>>();
        Ok(AppSelection::Only(ids.map_err(stored)?))
    }

    fn schedule(&self) -> Result<BackupSchedule, DomainError> {
        let repeat = match self.schedule_weekday.as_deref() {
            None => BackupRepeat::Daily,
            Some(day) if day.starts_with("monthly:") => {
                let n = day[8..].parse::<u8>().map_err(stored)?;
                if !(1..=31).contains(&n) {
                    return Err(stored("invalid monthly day"));
                }
                BackupRepeat::Monthly(n)
            }
            Some(day) => BackupRepeat::Weekly(parse_weekday(day).map_err(stored)?),
        };
        Ok(BackupSchedule {
            enabled: self.schedule_enabled,
            repeat,
            time: TimeOfDay::from_minute_of_day(count(self.schedule_minute)?).map_err(stored)?,
        })
    }

    fn last_test(&self) -> Result<Option<RestoreTest>, DomainError> {
        let Some(at) = self.test_at else {
            return Ok(None);
        };
        let stale: Vec<String> = match &self.test_stale {
            Some(json) => serde_json::from_str(json).map_err(stored)?,
            None => Vec::new(),
        };
        Ok(Some(RestoreTest {
            at: time_of(at),
            outcome: match &self.test_code {
                None => TestOutcome::Passed,
                Some(code) => TestOutcome::Failed { code: code.clone() },
            },
            restored: self.test_restored.as_deref().and_then(Subject::from_tag),
            stale: stale.iter().filter_map(|t| Subject::from_tag(t)).collect(),
        }))
    }
}

impl TryFrom<Row> for BackupPlan {
    type Error = DomainError;

    fn try_from(r: Row) -> Result<Self, DomainError> {
        let folders: Vec<String> = serde_json::from_str(&r.folders).map_err(stored)?;
        Ok(Self {
            id: PlanId(r.id),
            settings: PlanSettings {
                profile: BackupProfile::parse(&r.profile).map_err(stored)?,
                apps: r.apps()?,
                schedule: r.schedule()?,
                folders: folders
                    .iter()
                    .map(|f| RelativePath::parse(f))
                    .collect::<Result<_, _>>()
                    .map_err(stored)?,
                retention: Retention::new(
                    count(r.keep_last)?,
                    count(r.keep_daily)?,
                    count(r.keep_weekly)?,
                    count(r.keep_monthly)?,
                )
                .map_err(stored)?,
                stop_apps: r.stop_apps,
                restore_test: r.restore_test,
                system: r.system,
                name: r.name.clone(),
            },
            last_test: r.last_test()?,
            folder: RelativePath::parse(&r.folder).map_err(stored)?,
            password: BackupPassword::parse(&r.password).map_err(stored)?,
            created_at: time_of(r.created_at),
            schedule_since: time_of(r.schedule_since.max(r.created_at)),
        })
    }
}

/// The JSON columns of a plan's settings: all apps, app ids, folders.
pub(super) fn lists(s: &PlanSettings) -> (bool, String, String) {
    let (all, ids) = match &s.apps {
        AppSelection::All => (true, Vec::new()),
        AppSelection::Only(ids) => (false, ids.iter().map(AppId::as_str).collect()),
    };
    let folders: Vec<&str> = s.folders.iter().map(RelativePath::as_str).collect();
    (all, json(&ids), json(&folders))
}

/// The weekday column of a schedule.
pub(super) fn weekday(s: &BackupSchedule) -> Option<String> {
    match s.repeat {
        BackupRepeat::Daily => None,
        BackupRepeat::Weekly(day) => Some(weekday_name(day).to_owned()),
        BackupRepeat::Monthly(day) => Some(format!("monthly:{day}")),
    }
}

/// A list of strings as a JSON array; strings cannot fail to encode.
pub(super) fn json(list: &[&str]) -> String {
    serde_json::to_string(list).unwrap_or_else(|_| "[]".to_owned())
}
