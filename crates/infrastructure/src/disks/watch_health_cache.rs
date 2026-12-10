use lar_domain::disks::{HealthCache, HealthSnapshot};
use tokio::sync::watch;

/// The latest health snapshot in a `watch` channel: one writer (the monitor),
/// any number of readers, and readers never wait on a SMART read.
#[derive(Debug)]
pub struct WatchHealthCache {
    tx: watch::Sender<HealthSnapshot>,
}

impl Default for WatchHealthCache {
    fn default() -> Self {
        Self {
            tx: watch::Sender::new(HealthSnapshot::default()),
        }
    }
}

impl HealthCache for WatchHealthCache {
    fn latest(&self) -> HealthSnapshot {
        // Clone out at once: the borrow holds the channel's read lock.
        self.tx.borrow().clone()
    }

    fn publish(&self, snapshot: HealthSnapshot) {
        // send_replace works with no receivers, unlike send.
        self.tx.send_replace(snapshot);
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;

    #[test]
    fn publishes_and_reads_back() {
        let cache = WatchHealthCache::default();
        assert_eq!(cache.latest(), HealthSnapshot::default());
        let snap = HealthSnapshot {
            checked_at: Some(SystemTime::UNIX_EPOCH),
            ..HealthSnapshot::default()
        };
        cache.publish(snap.clone());
        assert_eq!(cache.latest(), snap);
    }
}
