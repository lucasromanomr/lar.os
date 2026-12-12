//! A plan's timetable and its restore test, as the API shows and takes them.

use lar_domain::DomainError;
use lar_domain::backups::{BackupRepeat, BackupSchedule, RestoreTest, TestOutcome};
use lar_domain::power::{TimeOfDay, parse_weekday, weekday_name};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::dto::{SubjectDto, rfc3339};

/// When a plan runs by itself, in the server's time zone.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BackupScheduleDto {
    pub enabled: bool,
    #[ts(type = "\"daily\" | \"weekly\" | \"monthly\"")]
    pub repeat: String,
    /// Lowercase English weekday (`sunday`); required when `repeat` is `weekly`.
    #[serde(default)]
    #[ts(optional)]
    pub weekday: Option<String>,
    /// Day of month, from 1 to 31.
    #[serde(default)]
    #[ts(optional)]
    pub day_of_month: Option<u8>,
    /// `HH:MM`, 24 hours.
    pub time: String,
}

impl BackupScheduleDto {
    pub(super) fn parse(self) -> Result<BackupSchedule, DomainError> {
        let repeat = match (self.repeat.as_str(), self.weekday.as_deref()) {
            ("daily", _) => BackupRepeat::Daily,
            ("weekly", Some(day)) => BackupRepeat::Weekly(parse_weekday(day)?),
            ("monthly", _) if self.day_of_month.is_some_and(|d| (1..=31).contains(&d)) => {
                BackupRepeat::Monthly(self.day_of_month.unwrap_or(1))
            }
            _ => {
                return Err(DomainError::Invalid(
                    "repeat must be daily, weekly with a weekday, or monthly with a day from 1 to 31".into(),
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
        let (repeat, weekday, day_of_month) = match s.repeat {
            BackupRepeat::Daily => ("daily", None, None),
            BackupRepeat::Weekly(day) => ("weekly", Some(weekday_name(day).to_owned()), None),
            BackupRepeat::Monthly(day) => ("monthly", None, Some(day)),
        };
        Self {
            enabled: s.enabled,
            repeat: repeat.to_owned(),
            weekday,
            day_of_month,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monthly_requires_a_valid_day() {
        let make = |day_of_month| BackupScheduleDto {
            enabled: true,
            repeat: "monthly".into(),
            weekday: None,
            day_of_month,
            time: "03:00".into(),
        };
        assert!(make(None).parse().is_err());
        assert!(make(Some(0)).parse().is_err());
        assert!(make(Some(32)).parse().is_err());
        assert_eq!(make(Some(31)).parse().unwrap().repeat, BackupRepeat::Monthly(31));
    }
}
