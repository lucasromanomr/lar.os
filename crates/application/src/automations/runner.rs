use std::sync::Arc;
use std::time::UNIX_EPOCH;

use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::automations::{
    Action, AppControl, Archiver, Automation, AutomationStore, Metric, Outcome, Trigger,
};
use lar_domain::notifications::{Category, Level, NewNotification, Notifier};

/// Carries out an automation's action, records how it went and tells the owner when it was
/// asked to (the Notify action) or when it failed.
#[derive(Clone)]
pub struct Runner {
    store: Arc<dyn AutomationStore>,
    apps: Arc<dyn AppControl>,
    notifier: Arc<dyn Notifier>,
    clock: Arc<dyn Clock>,
    archive: Option<Arc<dyn Archiver>>,
}

impl std::fmt::Debug for Runner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Runner").finish_non_exhaustive()
    }
}

impl Runner {
    pub fn new(
        store: Arc<dyn AutomationStore>,
        apps: Arc<dyn AppControl>,
        notifier: Arc<dyn Notifier>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            store,
            apps,
            notifier,
            clock,
            archive: None,
        }
    }

    pub fn with_archiver(mut self, archive: Arc<dyn Archiver>) -> Self {
        self.archive = Some(archive);
        self
    }

    /// Runs `a` once and returns what was recorded.
    pub async fn run(&self, a: &Automation) -> Result<Outcome, DomainError> {
        let error = match &a.action {
            Action::Notify => {
                self.notifier.notify(alert(a)).await;
                None
            }
            Action::Archive(rule) => {
                let result = match &self.archive {
                    Some(archiver) => archiver.archive(rule).await,
                    None => Err(DomainError::Unavailable("volume archive")),
                };
                match result {
                    Ok(counts) => {
                        let n = NewNotification::new(
                            Category::Tasks,
                            Level::Info,
                            "archive_verified",
                            format!(
                                "archive verified: {} new copies, {} matching",
                                counts.copied, counts.existing
                            ),
                        )
                        .with("name", a.name.as_str())
                        .with("copied", counts.copied)
                        .with("existing", counts.existing);
                        self.notifier.notify(n).await;
                        None
                    }
                    Err(_) => Some(
                        "Archive incomplete. Check disk, folder and file conflicts. Originals kept.".into(),
                    ),
                }
            }
            Action::App { app, action } => self.apps.control(app, *action).await.err().map(|e| e.to_string()),
        };
        if let Some(reason) = &error {
            tracing::warn!(automation = a.name.as_str(), %reason, "automation failed");
            let n = NewNotification::new(
                Category::Tasks,
                Level::Warning,
                if matches!(a.action, Action::Archive(_)) {
                    "archive_incomplete"
                } else {
                    "automation_failed"
                },
                format!("automation failed: {reason}"),
            )
            .with("name", a.name.as_str())
            .with("reason", reason);
            self.notifier.notify(n).await;
        } else {
            tracing::info!(automation = a.name.as_str(), "automation ran");
        }
        let outcome = Outcome {
            at: unix(self.clock.as_ref()),
            error,
        };
        self.store.record(a.id, &outcome).await?;
        Ok(outcome)
    }
}

/// Seconds since the epoch, 0 before it.
pub(super) fn unix(clock: &dyn Clock) -> i64 {
    clock
        .now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// The notification a Notify action sends: worded after what fired it.
fn alert(a: &Automation) -> NewNotification {
    let name = a.name.as_str();
    let (level, code) = match &a.trigger {
        Trigger::Daily { .. } | Trigger::Every { .. } => (Level::Info, "automation_reminder"),
        Trigger::Above { metric, .. } => (
            Level::Warning,
            match metric {
                Metric::Cpu => "automation_cpu_high",
                Metric::Memory => "automation_memory_high",
                Metric::Temperature => "automation_temperature_high",
                Metric::Disk => "automation_disk_high",
            },
        ),
        Trigger::AppDown { .. } => (Level::Warning, "automation_app_down"),
    };
    let mut n = NewNotification::new(Category::Tasks, level, code, format!("automation {name} ran"))
        .with("name", name);
    match &a.trigger {
        Trigger::Above { limit, minutes, .. } => n = n.with("limit", limit.round()).with("minutes", minutes),
        Trigger::AppDown { app } => n = n.with("app", app.as_str()),
        _ => {}
    }
    n
}
