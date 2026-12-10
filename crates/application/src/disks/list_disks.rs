use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::disks::{BlockDeviceProbe, Disk, Health, HealthCache};

/// One disk with the health the background monitor last saw.
#[derive(Debug, Clone, PartialEq)]
pub struct ListedDisk {
    pub disk: Disk,
    /// `None` until the monitor has read this disk.
    pub health: Option<Health>,
    /// Holds `/`, the LarOS's data or the files root.
    pub system: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiskListing {
    pub disks: Vec<ListedDisk>,
    pub checked_at: Option<SystemTime>,
}

/// Use case: show the disks. Never runs SMART; it reads the cached snapshot.
#[derive(Clone)]
pub struct ListDisks {
    probe: Arc<dyn BlockDeviceProbe>,
    cache: Arc<dyn HealthCache>,
    protected: Arc<[PathBuf]>,
}

impl std::fmt::Debug for ListDisks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListDisks").finish_non_exhaustive()
    }
}

impl ListDisks {
    /// `protected`: paths whose disk is the system's (`/`, data dir, files root).
    pub fn new(
        probe: Arc<dyn BlockDeviceProbe>,
        cache: Arc<dyn HealthCache>,
        protected: Vec<PathBuf>,
    ) -> Self {
        Self {
            probe,
            cache,
            protected: protected.into(),
        }
    }

    pub async fn execute(&self) -> Result<DiskListing, DomainError> {
        let disks = self.probe.disks().await?;
        let mut snapshot = self.cache.latest();
        let disks = disks
            .into_iter()
            .map(|disk| ListedDisk {
                health: snapshot.disks.remove(&disk.name),
                system: disk.holds_any(&self.protected),
                disk,
            })
            .collect();
        Ok(DiskListing {
            disks,
            checked_at: snapshot.checked_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::disks::{HealthIssue, HealthSnapshot, HealthStatus};

    use super::super::fakes::{FakeCache, FakeProbe, disk, name, nvme_root};
    use super::*;

    #[tokio::test]
    async fn joins_disks_with_cached_health() {
        let cache = Arc::new(FakeCache::default());
        let mut snapshot = HealthSnapshot {
            checked_at: Some(SystemTime::UNIX_EPOCH),
            ..HealthSnapshot::default()
        };
        snapshot
            .disks
            .insert(name("nvme0n1"), Health::unknown(HealthIssue::SmartToolMissing));
        lar_domain::disks::HealthCache::publish(cache.as_ref(), snapshot);
        let probe = Arc::new(FakeProbe::new(vec![nvme_root(), disk("sda", true)]));
        let listing = ListDisks::new(probe, cache, vec!["/".into()])
            .execute()
            .await
            .unwrap();
        assert_eq!(listing.checked_at, Some(SystemTime::UNIX_EPOCH));
        assert_eq!(listing.disks.len(), 2);
        let nvme = &listing.disks[0];
        assert!(nvme.system);
        assert_eq!(nvme.health.as_ref().unwrap().status, HealthStatus::Unknown);
        assert!(!listing.disks[1].system);
        assert!(listing.disks[1].health.is_none());
    }
}
