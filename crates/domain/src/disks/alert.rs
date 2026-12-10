use std::time::SystemTime;

use super::{DiskName, HealthStatus};

/// A disk got worse. Kept until someone dismisses it.
#[derive(Debug, Clone, PartialEq)]
pub struct DiskAlert {
    pub id: i64,
    pub disk: DiskName,
    pub model: Option<String>,
    pub serial: Option<String>,
    pub previous: HealthStatus,
    pub current: HealthStatus,
    /// Issue codes (`reallocated_sectors`, ...) at the time of the alert.
    pub issues: Vec<String>,
    pub created_at: SystemTime,
    pub dismissed: bool,
}

/// What the monitor hands to the store when a disk gets worse.
#[derive(Debug, Clone, PartialEq)]
pub struct NewDiskAlert {
    pub disk: DiskName,
    pub model: Option<String>,
    pub serial: Option<String>,
    pub previous: HealthStatus,
    pub current: HealthStatus,
    pub issues: Vec<String>,
    pub created_at: SystemTime,
}
