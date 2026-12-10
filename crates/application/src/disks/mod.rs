mod dismiss_disk_alert;
mod get_disk_health;
mod list_disk_alerts;
mod list_disks;
mod mount_lock;
mod mount_partition;
mod refresh_disk_health;
mod unmount_partition;

#[cfg(test)]
mod fakes;

pub use dismiss_disk_alert::DismissDiskAlert;
pub use get_disk_health::GetDiskHealth;
pub use list_disk_alerts::ListDiskAlerts;
pub use list_disks::{DiskListing, ListDisks, ListedDisk};
pub use mount_lock::MountLock;
pub use mount_partition::MountPartition;
pub use refresh_disk_health::{RefreshDiskHealth, RefreshOutcome};
pub use unmount_partition::UnmountPartition;

use lar_domain::DomainError;
use lar_domain::disks::{Disk, DiskName, Health, HealthIssue, Partition, SmartReader, assess};

/// Reads and judges one disk. Cards without SMART are `Unknown`, not an error.
async fn read_health(smart: &dyn SmartReader, disk: &Disk) -> Result<Health, DomainError> {
    if !disk.has_smart() {
        return Ok(Health::unknown(HealthIssue::NoSmart));
    }
    Ok(assess(&smart.read(disk).await?, disk.rotational))
}

/// The partition called `name` and the disk it belongs to.
fn find_partition<'a>(disks: &'a [Disk], name: &DiskName) -> Option<(&'a Disk, &'a Partition)> {
    disks.iter().find_map(|d| d.partition(name).map(|p| (d, p)))
}
