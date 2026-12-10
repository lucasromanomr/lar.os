use std::collections::BTreeMap;
use std::time::SystemTime;

use super::DiskName;

/// Overall state of a disk, from best to worst.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthStatus {
    Healthy,
    /// No way to tell (no SMART, or it could not be read). Never alarming.
    Unknown,
    Warning,
    Failing,
}

impl HealthStatus {
    fn rank(self) -> u8 {
        match self {
            Self::Healthy | Self::Unknown => 0,
            Self::Warning => 1,
            Self::Failing => 2,
        }
    }

    /// True when going from `previous` to `self` deserves an alert.
    pub fn is_worse_than(self, previous: Self) -> bool {
        self.rank() > previous.rank()
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Healthy => "healthy",
            Self::Unknown => "unknown",
            Self::Warning => "warning",
            Self::Failing => "failing",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "healthy" => Self::Healthy,
            "unknown" => Self::Unknown,
            "warning" => Self::Warning,
            "failing" => Self::Failing,
            _ => return None,
        })
    }
}

/// One reason behind a status. The UI turns the code into words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HealthIssue {
    /// The drive's own overall self-assessment failed.
    SmartFailed,
    /// An ATA attribute is at or below its vendor threshold right now.
    AttributeFailing(String),
    ReallocatedSectors(u64),
    PendingSectors(u64),
    OfflineUncorrectable(u64),
    HighTemperature(i32),
    /// NVMe critical warning bits (spec byte 0 of the health log).
    NvmeCriticalWarning(u8),
    /// NVMe spare blocks left, in percent, below the safe threshold.
    LowSpare(u8),
    /// NVMe estimated life used, in percent.
    WornOut(u8),
    MediaErrors(u64),
    /// SD cards and eMMC have no SMART.
    NoSmart,
    /// The device or its USB bridge does not pass SMART through.
    SmartUnsupported,
    /// `smartctl` is not installed.
    SmartToolMissing,
    SmartReadFailed,
    /// SMART answered but said nothing about the overall state.
    NoSmartStatus,
}

/// NVMe critical warning bits that mean the drive can no longer be trusted:
/// reliability degraded (bit 2) and media placed in read-only mode (bit 3).
const NVME_FATAL_BITS: u8 = 0b0000_1100;

impl HealthIssue {
    pub fn severity(&self) -> HealthStatus {
        match self {
            Self::SmartFailed | Self::AttributeFailing(_) => HealthStatus::Failing,
            Self::NvmeCriticalWarning(bits) if bits & NVME_FATAL_BITS != 0 => HealthStatus::Failing,
            Self::WornOut(p) if *p >= 100 => HealthStatus::Failing,
            Self::ReallocatedSectors(_)
            | Self::PendingSectors(_)
            | Self::OfflineUncorrectable(_)
            | Self::HighTemperature(_)
            | Self::NvmeCriticalWarning(_)
            | Self::LowSpare(_)
            | Self::WornOut(_)
            | Self::MediaErrors(_) => HealthStatus::Warning,
            Self::NoSmart
            | Self::SmartUnsupported
            | Self::SmartToolMissing
            | Self::SmartReadFailed
            | Self::NoSmartStatus => HealthStatus::Unknown,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::SmartFailed => "smart_failed",
            Self::AttributeFailing(_) => "attribute_failing",
            Self::ReallocatedSectors(_) => "reallocated_sectors",
            Self::PendingSectors(_) => "pending_sectors",
            Self::OfflineUncorrectable(_) => "offline_uncorrectable",
            Self::HighTemperature(_) => "high_temperature",
            Self::NvmeCriticalWarning(_) => "nvme_critical_warning",
            Self::LowSpare(_) => "low_spare",
            Self::WornOut(_) => "worn_out",
            Self::MediaErrors(_) => "media_errors",
            Self::NoSmart => "no_smart",
            Self::SmartUnsupported => "smart_unsupported",
            Self::SmartToolMissing => "smart_tool_missing",
            Self::SmartReadFailed => "smart_read_failed",
            Self::NoSmartStatus => "no_smart_status",
        }
    }
}

/// A raw counter worth showing next to the status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthAttribute {
    pub name: &'static str,
    pub value: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Health {
    pub status: HealthStatus,
    pub temperature_celsius: Option<i32>,
    pub power_on_hours: Option<u64>,
    pub attributes: Vec<HealthAttribute>,
    pub issues: Vec<HealthIssue>,
}

impl Health {
    /// Health from a list of issues: the worst one wins, none is healthy.
    pub fn from_issues(
        issues: Vec<HealthIssue>,
        temperature_celsius: Option<i32>,
        power_on_hours: Option<u64>,
        attributes: Vec<HealthAttribute>,
    ) -> Self {
        let status = if issues.is_empty() {
            HealthStatus::Healthy
        } else {
            issues
                .iter()
                .map(HealthIssue::severity)
                .fold(HealthStatus::Unknown, |worst, s| {
                    if s.is_worse_than(worst) { s } else { worst }
                })
        };
        Self {
            status,
            temperature_celsius,
            power_on_hours,
            attributes,
            issues,
        }
    }

    /// Nothing known, for one reason.
    pub fn unknown(reason: HealthIssue) -> Self {
        Self {
            status: HealthStatus::Unknown,
            temperature_celsius: None,
            power_on_hours: None,
            attributes: Vec::new(),
            issues: vec![reason],
        }
    }
}

/// Latest health of every disk, as the background monitor last saw it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HealthSnapshot {
    /// `None` until the first check finished.
    pub checked_at: Option<SystemTime>,
    pub disks: BTreeMap<DiskName, Health>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worst_issue_wins() {
        let h = Health::from_issues(
            vec![HealthIssue::ReallocatedSectors(1), HealthIssue::SmartFailed],
            None,
            None,
            vec![],
        );
        assert_eq!(h.status, HealthStatus::Failing);
    }

    #[test]
    fn no_issues_is_healthy_and_unknown_only_is_unknown() {
        assert_eq!(
            Health::from_issues(vec![], None, None, vec![]).status,
            HealthStatus::Healthy
        );
        assert_eq!(
            Health::from_issues(vec![HealthIssue::NoSmartStatus], None, None, vec![]).status,
            HealthStatus::Unknown
        );
    }

    #[test]
    fn unknown_never_counts_as_worse() {
        assert!(!HealthStatus::Unknown.is_worse_than(HealthStatus::Healthy));
        assert!(HealthStatus::Warning.is_worse_than(HealthStatus::Unknown));
        assert!(HealthStatus::Failing.is_worse_than(HealthStatus::Warning));
        assert!(!HealthStatus::Warning.is_worse_than(HealthStatus::Warning));
    }

    #[test]
    fn status_round_trips_as_text() {
        for s in [
            HealthStatus::Healthy,
            HealthStatus::Unknown,
            HealthStatus::Warning,
            HealthStatus::Failing,
        ] {
            assert_eq!(HealthStatus::parse(s.as_str()), Some(s));
        }
    }
}
