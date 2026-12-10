use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::disks::{
    AlertStore, BlockDeviceProbe, DiskAlert, DiskName, Health, HealthCache, HealthIssue, HealthSnapshot,
    HealthStatus, NewDiskAlert, SmartReader,
};

use super::read_health;

/// What one refresh found worth telling the operator.
#[derive(Debug, Default)]
pub struct RefreshOutcome {
    /// Disks that got worse since the last known state.
    pub alerts: Vec<DiskAlert>,
    /// Reads or writes that failed; the disk shows as `Unknown` meanwhile.
    pub failures: Vec<(DiskName, DomainError)>,
}

/// Use case: read SMART for every disk, publish the snapshot and record an
/// alert for each disk that got worse. Run by the background monitor only, so
/// the snapshot has a single writer.
#[derive(Clone)]
pub struct RefreshDiskHealth {
    probe: Arc<dyn BlockDeviceProbe>,
    smart: Arc<dyn SmartReader>,
    alerts: Arc<dyn AlertStore>,
    cache: Arc<dyn HealthCache>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for RefreshDiskHealth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RefreshDiskHealth").finish_non_exhaustive()
    }
}

impl RefreshDiskHealth {
    pub fn new(
        probe: Arc<dyn BlockDeviceProbe>,
        smart: Arc<dyn SmartReader>,
        alerts: Arc<dyn AlertStore>,
        cache: Arc<dyn HealthCache>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            probe,
            smart,
            alerts,
            cache,
            clock,
        }
    }

    pub async fn execute(&self) -> Result<RefreshOutcome, DomainError> {
        let disks = self.probe.disks().await?;
        let previous = self.cache.latest();
        let mut snapshot = HealthSnapshot::default();
        let mut outcome = RefreshOutcome::default();
        // One disk at a time: SMART reads wake drives and share one USB bus on the Pi.
        for disk in &disks {
            let health = match read_health(self.smart.as_ref(), disk).await {
                Ok(h) => h,
                Err(DomainError::Unavailable(_)) => Health::unknown(HealthIssue::SmartToolMissing),
                Err(e) => {
                    outcome.failures.push((disk.name.clone(), e));
                    Health::unknown(HealthIssue::SmartReadFailed)
                }
            };
            let baseline = match previous.disks.get(&disk.name).map(|h| h.status) {
                Some(known) if known != HealthStatus::Unknown => Ok(known),
                // First check since start, or the last one could not tell: use the
                // newest stored alert so a restart does not repeat old alerts.
                _ => self
                    .alerts
                    .last_status(&disk.name)
                    .await
                    .map(|s| s.unwrap_or(HealthStatus::Healthy)),
            };
            match baseline {
                Ok(baseline) if health.status.is_worse_than(baseline) => {
                    let alert = NewDiskAlert {
                        disk: disk.name.clone(),
                        model: disk.model.clone(),
                        serial: disk.serial.clone(),
                        previous: baseline,
                        current: health.status,
                        issues: health.issues.iter().map(|i| i.code().to_owned()).collect(),
                        created_at: self.clock.now(),
                    };
                    match self.alerts.record(alert).await {
                        Ok(a) => outcome.alerts.push(a),
                        Err(e) => outcome.failures.push((disk.name.clone(), e)),
                    }
                }
                Ok(_) => {}
                Err(e) => outcome.failures.push((disk.name.clone(), e)),
            }
            snapshot.disks.insert(disk.name.clone(), health);
        }
        snapshot.checked_at = Some(self.clock.now());
        self.cache.publish(snapshot);
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::disks::{AtaCounters, SmartData, SmartDetails, SmartReport};

    use super::super::fakes::{FakeAlerts, FakeCache, FakeClock, FakeProbe, FakeSmart, disk, name};
    use super::*;

    fn ata(reallocated: u64, passed: bool) -> SmartData {
        SmartData::Supported(SmartReport {
            passed: Some(passed),
            temperature_celsius: Some(30),
            power_on_hours: Some(1),
            details: SmartDetails::Ata(AtaCounters {
                reallocated_sectors: Some(reallocated),
                ..AtaCounters::default()
            }),
        })
    }

    struct World {
        smart: Arc<FakeSmart>,
        alerts: Arc<FakeAlerts>,
        cache: Arc<FakeCache>,
        uc: RefreshDiskHealth,
    }

    fn world() -> World {
        let smart = Arc::new(FakeSmart::healthy());
        let alerts = Arc::new(FakeAlerts::default());
        let cache = Arc::new(FakeCache::default());
        let uc = RefreshDiskHealth::new(
            Arc::new(FakeProbe::new(vec![disk("sda", false)])),
            smart.clone(),
            alerts.clone(),
            cache.clone(),
            Arc::new(FakeClock),
        );
        World {
            smart,
            alerts,
            cache,
            uc,
        }
    }

    fn status(w: &World) -> HealthStatus {
        w.cache.latest().disks[&name("sda")].status
    }

    #[tokio::test]
    async fn publishes_and_alerts_only_when_worse() {
        let w = world();
        let out = w.uc.execute().await.unwrap();
        assert!(out.alerts.is_empty());
        assert_eq!(status(&w), HealthStatus::Healthy);
        assert!(w.cache.latest().checked_at.is_some());

        w.smart.set(Ok(ata(4, true)));
        let out = w.uc.execute().await.unwrap();
        assert_eq!(out.alerts.len(), 1);
        assert_eq!(out.alerts[0].previous, HealthStatus::Healthy);
        assert_eq!(out.alerts[0].current, HealthStatus::Warning);
        assert_eq!(out.alerts[0].issues, vec!["reallocated_sectors"]);

        // Still warning: nothing new.
        assert!(w.uc.execute().await.unwrap().alerts.is_empty());

        w.smart.set(Ok(ata(4, false)));
        let out = w.uc.execute().await.unwrap();
        assert_eq!(out.alerts[0].current, HealthStatus::Failing);
        assert_eq!(w.alerts.count(), 2);
    }

    #[tokio::test]
    async fn unknown_in_between_does_not_repeat_the_alert() {
        let w = world();
        w.smart.set(Ok(ata(4, true)));
        w.uc.execute().await.unwrap();
        w.smart.set(Err("missing"));
        let out = w.uc.execute().await.unwrap();
        assert_eq!(status(&w), HealthStatus::Unknown);
        assert!(
            out.failures.is_empty(),
            "a missing tool is a state, not a failure"
        );
        w.smart.set(Ok(ata(4, true)));
        assert!(w.uc.execute().await.unwrap().alerts.is_empty());
        assert_eq!(w.alerts.count(), 1);
    }

    #[tokio::test]
    async fn restart_uses_the_stored_alert_as_baseline() {
        let w = world();
        w.smart.set(Ok(ata(4, true)));
        w.uc.execute().await.unwrap();
        // A fresh cache is what the server has after a restart.
        let fresh = RefreshDiskHealth::new(
            Arc::new(FakeProbe::new(vec![disk("sda", false)])),
            w.smart.clone(),
            w.alerts.clone(),
            Arc::new(FakeCache::default()),
            Arc::new(FakeClock),
        );
        assert!(fresh.execute().await.unwrap().alerts.is_empty());
    }

    #[tokio::test]
    async fn read_errors_are_reported_and_shown_as_unknown() {
        let w = world();
        w.smart.set(Err("broken"));
        let out = w.uc.execute().await.unwrap();
        assert_eq!(out.failures.len(), 1);
        assert_eq!(
            w.cache.latest().disks[&name("sda")].issues,
            vec![HealthIssue::SmartReadFailed]
        );
    }
}
