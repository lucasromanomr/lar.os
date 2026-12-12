//! Triggers and actions as short text for the database: `daily:480:127`, `every:6`,
//! `above:cpu:90:5`, `app_down:immich`; `notify`, `restart:immich`.

use lar_domain::DomainError;
use lar_domain::apps::{AppId, ContainerAction};
use lar_domain::automations::{Action, ArchiveRule, Metric, Trigger, Weekdays};

fn bad(what: &str) -> DomainError {
    DomainError::external("stored automation", format!("unreadable {what}"))
}

fn num<T: std::str::FromStr>(part: Option<&str>, what: &str) -> Result<T, DomainError> {
    part.and_then(|p| p.parse().ok()).ok_or_else(|| bad(what))
}

/// Writes a trigger.
pub fn trigger_text(t: &Trigger) -> String {
    match t {
        Trigger::Daily { minute, days } => format!("daily:{minute}:{}", days.bits()),
        Trigger::Every { hours } => format!("every:{hours}"),
        Trigger::Above {
            metric,
            limit,
            minutes,
        } => format!("above:{}:{limit}:{minutes}", metric.as_str()),
        Trigger::AppDown { app } => format!("app_down:{}", app.as_str()),
    }
}

/// Reads a trigger written by `trigger_text`.
pub fn trigger_of(s: &str) -> Result<Trigger, DomainError> {
    let mut p = s.split(':');
    match p.next() {
        Some("daily") => {
            let minute = num(p.next(), "time")?;
            Trigger::daily(minute, Weekdays::new(num(p.next(), "days")?)?)
        }
        Some("every") => Trigger::every(num(p.next(), "period")?),
        Some("above") => {
            let metric = Metric::parse(p.next().unwrap_or_default())?;
            Trigger::above(metric, num(p.next(), "limit")?, num(p.next(), "minutes")?)
        }
        Some("app_down") => Ok(Trigger::AppDown {
            app: AppId::parse(p.next().unwrap_or_default())?,
        }),
        _ => Err(bad("trigger")),
    }
}

/// Writes an action.
pub fn action_text(a: &Action) -> String {
    match a {
        Action::Notify => "notify".into(),
        Action::Archive(r) => format!("archive:{}:{}:{}:{}", r.days(), r.uuid(), r.volume(), r.source()),
        Action::App { app, action } => {
            let verb = match action {
                ContainerAction::Start => "start",
                ContainerAction::Stop => "stop",
                ContainerAction::Restart => "restart",
            };
            format!("{verb}:{}", app.as_str())
        }
    }
}

/// Reads an action written by `action_text`.
pub fn action_of(s: &str) -> Result<Action, DomainError> {
    if s == "notify" {
        return Ok(Action::Notify);
    }
    if let Some(args) = s.strip_prefix("archive:") {
        let mut parts = args.splitn(4, ':');
        let days = num(parts.next(), "days")?;
        let uuid = parts.next().unwrap_or_default();
        let volume = parts.next().unwrap_or_default();
        return ArchiveRule::new(parts.next().unwrap_or_default(), volume, uuid, days).map(Action::Archive);
    }
    let (verb, app) = s.split_once(':').ok_or_else(|| bad("action"))?;
    Ok(Action::App {
        app: AppId::parse(app)?,
        action: verb.parse()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_trigger_and_action_reads_back() {
        let app = AppId::parse("immich").unwrap();
        for t in [
            Trigger::daily(480, Weekdays::new(31).unwrap()).unwrap(),
            Trigger::every(6).unwrap(),
            Trigger::above(Metric::Temperature, 72.5, 5).unwrap(),
            Trigger::AppDown { app: app.clone() },
        ] {
            assert_eq!(trigger_of(&trigger_text(&t)).unwrap(), t);
        }
        for a in [
            Action::Notify,
            Action::Archive(ArchiveRule::new("Media/Summer", "My Drive", "aa-ef", 30).unwrap()),
            Action::App {
                app,
                action: ContainerAction::Stop,
            },
        ] {
            assert_eq!(action_of(&action_text(&a)).unwrap(), a);
        }
        assert!(trigger_of("weekly:1").is_err());
        assert!(action_of("explode:immich").is_err());
    }
}
