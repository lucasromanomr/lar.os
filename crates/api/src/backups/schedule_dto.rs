//! A plan's timetable and its restore test, as the API shows and takes them.

use lar_domain::DomainError;
use lar_domain::backups::{BackupSchedule, RestoreTest, TestOutcome};
use lar_domain::power::{Repeat, TimeOfDay, parse_weekday, weekday_name};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::dto::{SubjectDto, rfc3339};

/// When a plan runs by itself, in the server's time zone.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BackupScheduleDto {
    pub enabled: bool,
    #[ts(type = "\"daily\" | \"weekly\"")]
    pub repeat: String,
    /// Lowercase English weekday (`sunday`); required when `repeat` is `weekly`.
    #[serde(default)]
    #[ts(optional)]
    pub weekday: Option<String>,
    /// `HH:MM`, 24 hours.
    pub time: String,
}

impl BackupScheduleDto {
    pub(super) fn parse(self) -> Result<BackupSchedule, DomainError> {
        let repeat = match (self.repeat.as_str(), self.weekday.as_deref()) {
            ("daily", _) => Repeat::Daily,
            ("weekly", Some(day)) => Repeat::Weekly(parse_weekday(day)?),
            _ => {
                return Err(DomainError::Invalid(
                    "repeat must be daily, or weekly with a weekday".into(),
                ));
            }
        };
        Ok(BackupSchedule {
            enabled: self.enabled,
            repeat,
            time: TimeOfDay::parse(&self.time)?,
        })
    }
}

impl From<BackupSchedule> for BackupScheduleDto {
    fn from(s: BackupSchedule) -> Self {
        let (repeat, weekday) = match s.repeat {
            Repeat::Daily => ("daily", None),
            Repeat::Weekly(day) => ("weekly", Some(weekday_name(day).to_owned())),
        };
        Self {
            enabled: s.enabled,
            repeat: repeat.to_owned(),
            weekday,
            time: s.time.to_string(),
        }
    }
}

/// The newest restore test of a plan.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RestoreTestDto {
    /// RFC 3339, UTC.
    pub at: String,
    pub passed: bool,
    /// What failed (`errors.<code>` in the UI).
    pub code: Option<String>,
    /// The item whose newest copy was restored and verified.
    pub restored: Option<SubjectDto>,
    /// Items whose newest copy is missing or too old.
    pub stale: Vec<SubjectDto>,
}

impl From<RestoreTest> for RestoreTestDto {
    fn from(t: RestoreTest) -> Self {
        let code = match &t.outcome {
            TestOutcome::Passed => None,
            TestOutcome::Failed { code } => Some(code.clone()),
        };
        Self {
            at: rfc3339(t.at),
            passed: code.is_none(),
            code,
            restored: t.restored.as_ref().map(SubjectDto::from),
            stale: t.stale.iter().map(SubjectDto::from).collect(),
        }
    }
}
