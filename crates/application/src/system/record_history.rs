use std::sync::Arc;
use std::time::UNIX_EPOCH;

use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::system::{
    HistoryPoint, HistoryStore, KEEP_SECONDS, MetricsProbe, SelfUsageProbe, SystemMetrics,
};

/// Use case: keep one history point. Called once a minute by a background task; the probes
/// compare against their previous reading, so each point is the average of that minute.
#[derive(Clone)]
pub struct RecordHistory {
    metrics: Arc<dyn MetricsProbe>,
    own: Arc<dyn SelfUsageProbe>,
    store: Arc<dyn HistoryStore>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for RecordHistory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordHistory").finish_non_exhaustive()
    }
}

impl RecordHistory {
    /// `metrics` must be an instance of its own: sharing it with the live view would make
    /// each point cover only the time since the last live sample.
    pub fn new(
        metrics: Arc<dyn MetricsProbe>,
        own: Arc<dyn SelfUsageProbe>,
        store: Arc<dyn HistoryStore>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            metrics,
            own,
            store,
            clock,
        }
    }

    /// Takes the first reading of both probes without storing it: their first answer has
    /// nothing to compare against and would show an idle minute.
    pub async fn prime(&self) -> Result<(), DomainError> {
        self.metrics.metrics().await?;
        self.own.usage().await?;
        Ok(())
    }

    /// Samples, stores the point and drops points older than a week.
    pub async fn execute(&self) -> Result<HistoryPoint, DomainError> {
        let m = self.metrics.metrics().await?;
        let own = self.own.usage().await?;
        let now = self
            .clock
            .now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
        let point = HistoryPoint {
            at: now - now.rem_euclid(60),
            cpu_percent: m.cpu.total_percent,
            memory_percent: memory_percent(&m),
            temperature_celsius: m.temperature_celsius,
            rx_bytes_per_sec: m.network.iter().map(|n| n.rx_bytes_per_sec).sum(),
            tx_bytes_per_sec: m.network.iter().map(|n| n.tx_bytes_per_sec).sum(),
            lar_cpu_percent: own.cpu_percent,
            lar_memory_bytes: own.memory_bytes,
        };
        self.store.add(&point).await?;
        self.store.prune(now - KEEP_SECONDS).await?;
        Ok(point)
    }
}

#[allow(clippy::cast_precision_loss)] // a percentage needs no more than f32 precision
fn memory_percent(m: &SystemMetrics) -> f32 {
    if m.memory.total_bytes == 0 {
        return 0.0;
    }
    (m.memory.used_bytes as f64 / m.memory.total_bytes as f64 * 100.0) as f32
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::{Duration, SystemTime};

    use async_trait::async_trait;
    use lar_domain::system::{CpuUsage, MemoryUsage, NetworkRate, SelfUsage};

    use super::*;

    struct Probe;

    #[async_trait]
    impl MetricsProbe for Probe {
        async fn metrics(&self) -> Result<SystemMetrics, DomainError> {
            let net = |i: &str, rx, tx| NetworkRate {
                interface: i.into(),
                rx_bytes_per_sec: rx,
                tx_bytes_per_sec: tx,
            };
            Ok(SystemMetrics {
                cpu: CpuUsage {
                    total_percent: 12.5,
                    per_core_percent: vec![],
                },
                memory: MemoryUsage {
                    total_bytes: 8,
                    used_bytes: 2,
                    swap_total_bytes: 0,
                    swap_used_bytes: 0,
                },
                disks: vec![],
                network: vec![net("eth0", 100, 10), net("tailscale0", 50, 5)],
                temperature_celsius: Some(48.0),
            })
        }
    }

    struct Own;

    #[async_trait]
    impl SelfUsageProbe for Own {
        async fn usage(&self) -> Result<SelfUsage, DomainError> {
            Ok(SelfUsage {
                cpu_percent: 0.5,
                memory_bytes: 30_000_000,
            })
        }
    }

    #[derive(Default)]
    struct Store {
        points: Mutex<Vec<HistoryPoint>>,
        pruned: Mutex<Vec<i64>>,
    }

    #[async_trait]
    impl HistoryStore for Store {
        async fn add(&self, point: &HistoryPoint) -> Result<(), DomainError> {
            self.points.lock().unwrap().push(point.clone());
            Ok(())
        }
        async fn read(&self, _: i64, _: i64) -> Result<Vec<HistoryPoint>, DomainError> {
            Ok(self.points.lock().unwrap().clone())
        }
        async fn prune(&self, before: i64) -> Result<(), DomainError> {
            self.pruned.lock().unwrap().push(before);
            Ok(())
        }
    }

    struct At(u64);

    impl Clock for At {
        fn now(&self) -> SystemTime {
            UNIX_EPOCH + Duration::from_secs(self.0)
        }
    }

    #[tokio::test]
    async fn stores_one_point_per_minute_and_forgets_after_a_week() {
        let store = Arc::new(Store::default());
        let record = RecordHistory::new(
            Arc::new(Probe),
            Arc::new(Own),
            store.clone(),
            Arc::new(At(1_000_030)),
        );
        record.prime().await.unwrap();
        assert!(store.points.lock().unwrap().is_empty());
        let p = record.execute().await.unwrap();
        assert_eq!(p.at, 1_000_020);
        assert!((p.memory_percent - 25.0).abs() < f32::EPSILON);
        assert_eq!((p.rx_bytes_per_sec, p.tx_bytes_per_sec), (150, 15));
        assert_eq!(p.lar_memory_bytes, 30_000_000);
        assert_eq!(store.points.lock().unwrap().len(), 1);
        assert_eq!(*store.pruned.lock().unwrap(), [1_000_030 - KEEP_SECONDS]);
    }
}
