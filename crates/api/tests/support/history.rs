//! A fake history store for `GetHistory`, shared by the system route tests.

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use lar_application::system::GetHistory;
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::system::{HistoryPoint, HistoryStore};

/// The use case over a store that answers two one-minute points, whatever is asked.
pub fn get_history() -> GetHistory {
    GetHistory::new(Arc::new(TwoPoints), Arc::new(Noon))
}

struct TwoPoints;

#[async_trait]
impl HistoryStore for TwoPoints {
    async fn add(&self, _: &HistoryPoint) -> Result<(), DomainError> {
        Ok(())
    }
    async fn read(&self, _: i64, _: i64) -> Result<Vec<HistoryPoint>, DomainError> {
        let p = |at, cpu| HistoryPoint {
            at,
            cpu_percent: cpu,
            memory_percent: 40.0,
            temperature_celsius: None,
            rx_bytes_per_sec: 1000,
            tx_bytes_per_sec: 100,
            lar_cpu_percent: 0.5,
            lar_memory_bytes: 30_000_000,
        };
        Ok(vec![p(60, 10.0), p(120, 20.0)])
    }
    async fn prune(&self, _: i64) -> Result<(), DomainError> {
        Ok(())
    }
}

struct Noon;

impl Clock for Noon {
    fn now(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(43_200)
    }
}
