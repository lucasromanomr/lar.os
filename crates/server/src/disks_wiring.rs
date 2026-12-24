//! The disks feature: local disks, their health and their alerts.

use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

use lar_api::disks::DisksState;
use lar_application::disks::{
    DismissDiskAlert, GetDiskHealth, ListDiskAlerts, ListDisks, MountLock, MountPartition, RefreshDiskHealth,
    UnmountPartition,
};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::auth::SystemClock;
use lar_infrastructure::disks::{
    LsblkProbe, SmartctlReader, SqliteAlertStore, SystemMounter, WatchHealthCache,
};

/// Disks holding a path in `protected` are never mounted or unmounted from the UI; the others are
/// mounted below `volumes`. The second value checks the health, run by `disks_monitor`.
pub fn build(db: SqlitePool, protected: Vec<PathBuf>, volumes: &Path) -> (DisksState, RefreshDiskHealth) {
    let disk_probe = Arc::new(LsblkProbe);
    let smart = Arc::new(SmartctlReader::default());
    let disk_alerts = Arc::new(SqliteAlertStore::new(db));
    let disk_health = Arc::new(WatchHealthCache::default());
    let mounter = Arc::new(SystemMounter::new(volumes.to_path_buf()));
    let mount_lock = MountLock::default();
    let disks = DisksState {
        list: ListDisks::new(disk_probe.clone(), disk_health.clone(), protected.clone()),
        health: GetDiskHealth::new(disk_probe.clone(), smart.clone()),
        mount: MountPartition::new(
            disk_probe.clone(),
            mounter.clone(),
            mount_lock.clone(),
            protected.clone(),
        ),
        unmount: UnmountPartition::new(
            disk_probe.clone(),
            mounter,
            mount_lock,
            volumes.to_path_buf(),
            protected,
        ),
        list_alerts: ListDiskAlerts::new(disk_alerts.clone()),
        dismiss_alert: DismissDiskAlert::new(disk_alerts.clone()),
    };
    let refresh = RefreshDiskHealth::new(disk_probe, smart, disk_alerts, disk_health, Arc::new(SystemClock));
    (disks, refresh)
}
