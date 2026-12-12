use std::sync::{Arc, Mutex};

use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::automations::{Action, AppControl, AutomationStore, Moment, Readings, Watch};
use lar_domain::power::LocalOffset;
use lar_domain::system::{MetricsProbe, SystemMetrics};
use time::{OffsetDateTime, UtcOffset};

use super::Runner;
use super::runner::unix;

#[derive(Debug, Clone, Copy)]
enum Group {
    All,
    Routine,
    Archive,
}

/// Use case: the once-a-minute check. Reads the clock, the machine and the apps, asks the
/// watch which automations are due and runs them one after another.
#[derive(Clone)]
pub struct CheckAutomations {
    store: Arc<dyn AutomationStore>,
    runner: Runner,
    apps: Arc<dyn AppControl>,
    metrics: Arc<dyn MetricsProbe>,
    offset: Arc<dyn LocalOffset>,
    clock: Arc<dyn Clock>,
    watch: Arc<Mutex<Watch>>,
    group: Group,
}

impl std::fmt::Debug for CheckAutomations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CheckAutomations").finish_non_exhaustive()
    }
}

impl CheckAutomations {
    /// `metrics` should be an instance of its own, so CPU is averaged over the minute.
    pub fn new(
        store: Arc<dyn AutomationStore>,
        runner: Runner,
        apps: Arc<dyn AppControl>,
        metrics: Arc<dyn MetricsProbe>,
        offset: Arc<dyn LocalOffset>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            store,
            runner,
            apps,
            metrics,
            offset,
            clock,
            watch: Arc::default(),
            group: Group::All,
        }
    }

    /// Give potentially long archive jobs their own watch and minute loop.
    pub fn split_archives(mut self) -> (Self, Self) {
        let archive = Self {
            group: Group::Archive,
            watch: Arc::default(),
            ..self.clone()
        };
        self.group = Group::Routine;
        (self, archive)
    }

    /// Runs what is due now; returns how many ran.
    pub async fn execute(&self) -> Result<usize, DomainError> {
        let mut all = self.store.list().await?;
        all.retain(|a| match self.group {
            Group::All => true,
            Group::Routine => !matches!(a.action, Action::Archive(_)),
            Group::Archive => matches!(a.action, Action::Archive(_)),
        });
        if all.is_empty() {
            return Ok(0);
        }
        let moment = self.moment().await;
        let due: Vec<_> = {
            let mut watch = self
                .watch
                .lock()
                .map_err(|_| DomainError::Unavailable("automation watch"))?;
            watch.keep_only(&all.iter().map(|a| a.id).collect::<Vec<_>>());
            all.into_iter().filter(|a| watch.due(a, &moment)).collect()
        };
        // One automation that cannot record its run must not hold back the others due now.
        for a in &due {
            if let Err(e) = self.runner.run(a).await {
                tracing::warn!(automation = a.name.as_str(), error = %e, "automation run not recorded");
            }
        }
        Ok(due.len())
    }

    async fn moment(&self) -> Moment {
        let now = unix(self.clock.as_ref());
        let offset = self.offset.offset().await.unwrap_or(UtcOffset::UTC);
        let local = OffsetDateTime::from(self.clock.now()).to_offset(offset);
        // A failed read counts as "nothing known": readings at 0 and no app statuses never fire.
        // Archives are time-based. Sampling shared CPU counters twice would skew routine checks.
        let (readings, apps) = if matches!(self.group, Group::Archive) {
            (Readings::default(), Vec::new())
        } else {
            let sample = self
                .metrics
                .metrics()
                .await
                .map(|m| readings(&m))
                .unwrap_or_default();
            (sample, self.apps.statuses().await.unwrap_or_default())
        };
        Moment {
            now,
            local_minute: u16::from(local.hour()) * 60 + u16::from(local.minute()),
            weekday: local.weekday().number_days_from_monday(),
            readings,
            apps,
        }
    }
}

/// What the triggers compare against, from one metrics sample.
#[allow(clippy::cast_precision_loss)] // percentages need no more than f32 precision
fn readings(m: &SystemMetrics) -> Readings {
    let share = |used: u64, total: u64| {
        if total == 0 {
            0.0
        } else {
            (used as f64 / total as f64 * 100.0) as f32
        }
    };
    Readings {
        cpu: m.cpu.total_percent,
        memory: share(m.memory.used_bytes, m.memory.total_bytes),
        temperature: m.temperature_celsius,
        disk: m
            .disks
            .iter()
            .map(|d| share(d.used_bytes, d.total_bytes))
            .fold(0.0, f32::max),
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::World;
    use lar_domain::automations::{Action, AutomationName, Metric, NewAutomation, Trigger};

    fn named(name: &str, trigger: Trigger, action: Action) -> NewAutomation {
        NewAutomation {
            name: AutomationName::new(name).unwrap(),
            trigger,
            action,
        }
    }

    #[tokio::test]
    async fn archive_and_routine_watches_only_execute_their_own_actions() {
        let w = World::new();
        let time = Trigger::daily(0, lar_domain::automations::Weekdays::ALL).unwrap();
        let rule = lar_domain::automations::ArchiveRule::new("Media/Events", "USB", "ad-12", 7).unwrap();
        w.add(named("Copy", time.clone(), Action::Archive(rule))).await;
        w.add(named("Reminder", time, Action::Notify)).await;
        let (routine, archive) = w.check().split_archives();
        assert_eq!(routine.execute().await.unwrap(), 1);
        assert_eq!(w.sent()[0].code, "automation_reminder");
        assert!(w.store_last(1).is_none());
        assert_eq!(archive.execute().await.unwrap(), 1);
        // No drive adapter in this fixture: this reports failure, never a verified copy.
        assert_eq!(w.sent()[1].code, "archive_incomplete");
        assert_eq!(archive.execute().await.unwrap(), 0);
        assert_eq!(routine.execute().await.unwrap(), 0);
    }

    #[tokio::test]
    async fn a_hot_cpu_is_reported_once_it_holds() {
        let w = World::new();
        w.add(named(
            "Hot",
            Trigger::above(Metric::Cpu, 50.0, 1).unwrap(),
            Action::Notify,
        ))
        .await;
        let check = w.check();
        w.cpu(90.0);
        assert_eq!(check.execute().await.unwrap(), 0);
        w.advance(60);
        assert_eq!(check.execute().await.unwrap(), 1);
        let sent = w.sent();
        assert_eq!(sent[0].code, "automation_cpu_high");
        assert_eq!(sent[0].param("limit"), Some("50"));
        assert!(w.store_last(1).unwrap().error.is_none());
    }

    #[tokio::test]
    async fn the_daily_restart_runs_at_local_time() {
        let w = World::new();
        let app = lar_domain::apps::AppId::parse("immich").unwrap();
        // The world clock reads 03:00 UTC, Brasília (-3): local midnight, a Thursday.
        let t = Trigger::daily(0, lar_domain::automations::Weekdays::ALL).unwrap();
        w.add(named(
            "Night",
            t,
            Action::App {
                app: app.clone(),
                action: lar_domain::apps::ContainerAction::Restart,
            },
        ))
        .await;
        assert_eq!(w.check().execute().await.unwrap(), 1);
        assert_eq!(
            w.controlled(),
            [(app, lar_domain::apps::ContainerAction::Restart)]
        );
    }

    #[tokio::test]
    async fn a_failed_action_is_recorded_and_reported() {
        let w = World::new();
        w.fail_control();
        let app = lar_domain::apps::AppId::parse("immich").unwrap();
        let t = Trigger::daily(0, lar_domain::automations::Weekdays::ALL).unwrap();
        w.add(named(
            "Night",
            t,
            Action::App {
                app,
                action: lar_domain::apps::ContainerAction::Stop,
            },
        ))
        .await;
        w.check().execute().await.unwrap();
        assert!(w.store_last(1).unwrap().error.is_some());
        assert_eq!(w.sent()[0].code, "automation_failed");
    }
}
