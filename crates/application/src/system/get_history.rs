use std::sync::Arc;
use std::time::UNIX_EPOCH;

use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::system::{HistoryPoint, HistoryRange, HistoryStore};

/// Use case: the usage history of the last hour, day or week, in chart-sized buckets.
#[derive(Clone)]
pub struct GetHistory {
    store: Arc<dyn HistoryStore>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for GetHistory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetHistory").finish_non_exhaustive()
    }
}

impl GetHistory {
    pub fn new(store: Arc<dyn HistoryStore>, clock: Arc<dyn Clock>) -> Self {
        Self { store, clock }
    }

    /// Averaged points of `range`, oldest first. Gaps (the server was off) are simply missing.
    pub async fn execute(&self, range: HistoryRange) -> Result<Vec<HistoryPoint>, DomainError> {
        let now = self
            .clock
            .now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
        let bucket = range.bucket_seconds();
        // Start on a bucket edge so the first bucket is whole.
        let since = now - range.span_seconds();
        self.store
            .read(since - since.rem_euclid(bucket) + bucket, bucket)
            .await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::{Duration, SystemTime};

    use async_trait::async_trait;

    use super::*;

    #[derive(Default)]
    struct Store(Mutex<Vec<(i64, i64)>>);

    #[async_trait]
    impl HistoryStore for Store {
        async fn add(&self, _: &HistoryPoint) -> Result<(), DomainError> {
            Ok(())
        }
        async fn read(&self, since: i64, bucket: i64) -> Result<Vec<HistoryPoint>, DomainError> {
            self.0.lock().unwrap().push((since, bucket));
            Ok(vec![])
        }
        async fn prune(&self, _: i64) -> Result<(), DomainError> {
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
    async fn asks_for_whole_buckets_of_the_range() {
        let store = Arc::new(Store::default());
        let get = GetHistory::new(store.clone(), Arc::new(At(100_000)));
        get.execute(HistoryRange::Day).await.unwrap();
        get.execute(HistoryRange::Hour).await.unwrap();
        let asked = store.0.lock().unwrap().clone();
        // 100_000 - 86_400 = 13_600 → next 5-minute edge 13_800.
        assert_eq!(asked, [(13_800, 300), (96_420, 60)]);
    }
}
