//! Background SMART check: at start, then every few hours, until shutdown.

use std::time::Duration;

use lar_application::disks::RefreshDiskHealth;
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;

/// Six hours: SMART counters move slowly and every read wakes sleeping drives.
pub const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// Runs `refresh` now and then every `every`, logging alerts and failures.
/// Stops as soon as `cancel` fires, even mid-check (a running smartctl is killed).
pub fn spawn(refresh: RefreshDiskHealth, every: Duration, cancel: CancellationToken) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(every);
        // After a long check or a suspended machine, wait a full period instead of bursting.
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                () = cancel.cancelled() => break,
                _ = ticks.tick() => {}
            }
            let outcome = tokio::select! {
                () = cancel.cancelled() => break,
                outcome = refresh.execute() => outcome,
            };
            match outcome {
                Ok(outcome) => {
                    for a in &outcome.alerts {
                        tracing::warn!(
                            disk = %a.disk,
                            model = a.model.as_deref().unwrap_or(""),
                            previous = a.previous.as_str(),
                            current = a.current.as_str(),
                            issues = %a.issues.join(","),
                            "disk health got worse"
                        );
                    }
                    for (disk, e) in &outcome.failures {
                        tracing::warn!(%disk, error = %e, "disk health check failed");
                    }
                }
                Err(e) => tracing::warn!(error = %e, "disk listing failed"),
            }
        }
        tracing::debug!("disk monitor stopped");
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::SystemTime;

    use async_trait::async_trait;
    use lar_domain::DomainError;
    use lar_domain::auth::Clock;
    use lar_domain::disks::{
        AlertStore, BlockDeviceProbe, Disk, DiskAlert, DiskName, HealthCache, HealthSnapshot, HealthStatus,
        NewDiskAlert, SmartData, SmartReader,
    };

    use super::*;

    /// Counts listings; `hang` makes every listing wait forever, like a stuck tool.
    struct Probe {
        calls: AtomicUsize,
        hang: bool,
    }

    #[async_trait]
    impl BlockDeviceProbe for Probe {
        async fn disks(&self) -> Result<Vec<Disk>, DomainError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.hang {
                std::future::pending::<()>().await;
            }
            Ok(vec![])
        }
    }

    struct Nothing;

    #[async_trait]
    impl SmartReader for Nothing {
        async fn read(&self, _: &Disk) -> Result<SmartData, DomainError> {
            Ok(SmartData::NotSupported)
        }
    }

    #[async_trait]
    impl AlertStore for Nothing {
        async fn record(&self, _: NewDiskAlert) -> Result<DiskAlert, DomainError> {
            Err(DomainError::Unavailable("alerts"))
        }
        async fn recent(&self, _: u32) -> Result<Vec<DiskAlert>, DomainError> {
            Ok(vec![])
        }
        async fn dismiss(&self, _: i64) -> Result<(), DomainError> {
            Ok(())
        }
        async fn last_status(&self, _: &DiskName) -> Result<Option<HealthStatus>, DomainError> {
            Ok(None)
        }
    }

    impl HealthCache for Nothing {
        fn latest(&self) -> HealthSnapshot {
            HealthSnapshot::default()
        }
        fn publish(&self, _: HealthSnapshot) {}
    }

    impl Clock for Nothing {
        fn now(&self) -> SystemTime {
            SystemTime::UNIX_EPOCH
        }
    }

    fn refresh(probe: Arc<Probe>) -> RefreshDiskHealth {
        let n = Arc::new(Nothing);
        RefreshDiskHealth::new(probe, n.clone(), n.clone(), n.clone(), n)
    }

    #[tokio::test(start_paused = true)]
    async fn checks_at_start_and_every_period() {
        let probe = Arc::new(Probe {
            calls: AtomicUsize::new(0),
            hang: false,
        });
        let cancel = CancellationToken::new();
        let task = spawn(refresh(probe.clone()), EVERY, cancel.clone());
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(probe.calls.load(Ordering::SeqCst), 1);
        tokio::time::sleep(EVERY).await;
        assert_eq!(probe.calls.load(Ordering::SeqCst), 2);
        cancel.cancel();
        task.await.unwrap();
    }

    #[tokio::test]
    async fn stops_even_in_the_middle_of_a_check() {
        let probe = Arc::new(Probe {
            calls: AtomicUsize::new(0),
            hang: true,
        });
        let cancel = CancellationToken::new();
        let task = spawn(refresh(probe.clone()), EVERY, cancel.clone());
        while probe.calls.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
        cancel.cancel();
        tokio::time::timeout(Duration::from_secs(1), task)
            .await
            .expect("monitor did not stop")
            .unwrap();
    }
}
