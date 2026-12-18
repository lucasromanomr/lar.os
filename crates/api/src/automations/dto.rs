use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lar_domain::DomainError;
use lar_domain::apps::{AppId, ContainerAction};
use lar_domain::automations::{
    Action, ArchiveRule, Automation, AutomationName, Metric, NewAutomation, Outcome, Trigger, Weekdays,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

/// When an automation runs. `kind` picks which other fields count:
/// `daily` (minute, days), `every` (hours), `above` (metric, limit, minutes), `appDown` (app).
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AutomationTriggerDto {
    pub kind: String,
    /// Local minutes since midnight.
    #[ts(optional)]
    pub minute: Option<u16>,
    /// Bit 0 = Monday ... bit 6 = Sunday.
    #[ts(optional)]
    pub days: Option<u8>,
    #[ts(optional)]
    pub hours: Option<u8>,
    /// `cpu`, `memory`, `temperature` or `disk`.
    #[ts(optional)]
    pub metric: Option<String>,
    #[ts(optional)]
    pub limit: Option<f32>,
    #[ts(optional)]
    pub minutes: Option<u8>,
    #[ts(optional)]
    pub app: Option<String>,
}

/// Copy eligible files to an external disk, retaining the originals.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ArchiveRuleDto {
    pub source: String,
    pub volume: String,
    pub uuid: String,
    pub days: u16,
}

/// An automation action and the parameters for that kind.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AutomationActionDto {
    #[ts(optional)]
    pub archive: Option<ArchiveRuleDto>,
    pub kind: String,
    #[ts(optional)]
    pub app: Option<String>,
}

/// How the last run went.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AutomationOutcomeDto {
    pub at: String,
    /// English reason when it failed.
    pub error: Option<String>,
}

/// One automation.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AutomationDto {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub trigger: AutomationTriggerDto,
    pub action: AutomationActionDto,
    pub enabled: bool,
    pub last: Option<AutomationOutcomeDto>,
}

/// Body of `POST /api/v1/automations`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewAutomationDto {
    pub name: String,
    pub trigger: AutomationTriggerDto,
    pub action: AutomationActionDto,
}

fn missing(field: &str) -> DomainError {
    DomainError::Invalid(format!("{field} is required for this kind"))
}

impl AutomationTriggerDto {
    fn into_domain(self) -> Result<Trigger, DomainError> {
        match self.kind.as_str() {
            "daily" => Trigger::daily(
                self.minute.ok_or_else(|| missing("minute"))?,
                self.days.map_or(Ok(Weekdays::ALL), Weekdays::new)?,
            ),
            "every" => Trigger::every(self.hours.ok_or_else(|| missing("hours"))?),
            "above" => Trigger::above(
                Metric::parse(self.metric.as_deref().unwrap_or_default())?,
                self.limit.ok_or_else(|| missing("limit"))?,
                self.minutes.ok_or_else(|| missing("minutes"))?,
            ),
            "appDown" => Ok(Trigger::AppDown {
                app: AppId::parse(self.app.as_deref().unwrap_or_default())?,
            }),
            _ => Err(DomainError::Invalid("unknown trigger kind".into())),
        }
    }
}

impl From<Trigger> for AutomationTriggerDto {
    fn from(t: Trigger) -> Self {
        match t {
            Trigger::Daily { minute, days } => Self {
                kind: "daily".into(),
                minute: Some(minute),
                days: Some(days.bits()),
                ..Self::default()
            },
            Trigger::Every { hours } => Self {
                kind: "every".into(),
                hours: Some(hours),
                ..Self::default()
            },
            Trigger::Above {
                metric,
                limit,
                minutes,
            } => Self {
                kind: "above".into(),
                metric: Some(metric.as_str().into()),
                limit: Some(limit),
                minutes: Some(minutes),
                ..Self::default()
            },
            Trigger::AppDown { app } => Self {
                kind: "appDown".into(),
                app: Some(app.as_str().into()),
                ..Self::default()
            },
        }
    }
}

impl AutomationActionDto {
    fn into_domain(self) -> Result<Action, DomainError> {
        if self.kind == "archive" {
            let r = self.archive.ok_or_else(|| missing("archive"))?;
            return ArchiveRule::new(&r.source, &r.volume, &r.uuid, r.days).map(Action::Archive);
        }
        if self.kind == "notify" {
            return Ok(Action::Notify);
        }
        let action: ContainerAction = self.kind.parse()?;
        Ok(Action::App {
            app: AppId::parse(self.app.as_deref().unwrap_or_default())?,
            action,
        })
    }
}

impl From<Action> for AutomationActionDto {
    fn from(a: Action) -> Self {
        match a {
            Action::Archive(r) => Self {
                kind: "archive".into(),
                archive: Some(ArchiveRuleDto {
                    source: r.source().into(),
                    volume: r.volume().into(),
                    uuid: r.uuid().into(),
                    days: r.days(),
                }),
                app: None,
            },
            Action::Notify => Self {
                archive: None,
                kind: "notify".into(),
                app: None,
            },
            Action::App { app, action } => {
                let kind = match action {
                    ContainerAction::Start => "start",
                    ContainerAction::Stop => "stop",
                    ContainerAction::Restart => "restart",
                };
                Self {
                    archive: None,
                    kind: kind.into(),
                    app: Some(app.as_str().into()),
                }
            }
        }
    }
}

impl NewAutomationDto {
    pub(super) fn into_domain(self) -> Result<NewAutomation, DomainError> {
        if self.action.kind == "archive" && !matches!(self.trigger.kind.as_str(), "daily" | "every") {
            return Err(DomainError::Invalid("archives require a time or interval".into()));
        }
        Ok(NewAutomation {
            name: AutomationName::new(&self.name)?,
            trigger: self.trigger.into_domain()?,
            action: self.action.into_domain()?,
        })
    }
}

impl From<Outcome> for AutomationOutcomeDto {
    fn from(o: Outcome) -> Self {
        let t: SystemTime = UNIX_EPOCH + Duration::from_secs(u64::try_from(o.at).unwrap_or(0));
        Self {
            at: OffsetDateTime::from(t).format(&Rfc3339).unwrap_or_default(),
            error: o.error,
        }
    }
}

impl From<Automation> for AutomationDto {
    fn from(a: Automation) -> Self {
        Self {
            id: a.id,
            name: a.name.as_str().into(),
            trigger: a.trigger.into(),
            action: a.action.into(),
            enabled: a.enabled,
            last: a.last.map(Into::into),
        }
    }
}
