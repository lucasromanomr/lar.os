use super::{Health, HealthAttribute, HealthIssue};

/// What a SMART read returned, already decoded from the tool's output.
#[derive(Debug, Clone, PartialEq)]
pub enum SmartData {
    Supported(SmartReport),
    /// The device answered but has no SMART to offer (USB stick, plain bridge).
    NotSupported,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SmartReport {
    /// The drive's own overall verdict, when it gives one.
    pub passed: Option<bool>,
    pub temperature_celsius: Option<i32>,
    pub power_on_hours: Option<u64>,
    pub details: SmartDetails,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SmartDetails {
    Ata(AtaCounters),
    Nvme(NvmeLog),
    /// SCSI and others: only the overall verdict and temperature.
    Other,
}

/// The ATA attributes that predict failure. `None` when the drive lacks one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AtaCounters {
    pub reallocated_sectors: Option<u64>,
    pub pending_sectors: Option<u64>,
    pub offline_uncorrectable: Option<u64>,
    /// Names of attributes at or below their threshold right now.
    pub failing_now: Vec<String>,
}

/// The NVMe health log fields that matter.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NvmeLog {
    pub critical_warning: u8,
    pub available_spare: u8,
    pub available_spare_threshold: u8,
    pub percentage_used: u8,
    pub media_errors: u64,
}

/// Hard drives run cooler; past these temperatures wear speeds up.
const HDD_HOT_CELSIUS: i32 = 55;
const SSD_HOT_CELSIUS: i32 = 70;
/// Used when an NVMe drive reports a spare threshold of 0.
const DEFAULT_SPARE_THRESHOLD: u8 = 10;
const WEAR_WARNING_PERCENT: u8 = 90;

/// Turns raw SMART values into a status and its reasons.
pub fn assess(data: &SmartData, rotational: bool) -> Health {
    let report = match data {
        SmartData::NotSupported => return Health::unknown(HealthIssue::SmartUnsupported),
        SmartData::Supported(r) => r,
    };
    let mut issues = Vec::new();
    let mut attributes = Vec::new();
    // smartctl sets `passed = false` for any NVMe critical-warning bit, so with an
    // NVMe log the bits decide (a temperature or spare bit is a warning, not a failure).
    let nvme = matches!(report.details, SmartDetails::Nvme(_));
    if report.passed == Some(false) && !nvme {
        issues.push(HealthIssue::SmartFailed);
    }
    match &report.details {
        SmartDetails::Ata(ata) => ata_issues(ata, &mut issues, &mut attributes),
        SmartDetails::Nvme(log) => nvme_issues(log, &mut issues, &mut attributes),
        SmartDetails::Other if report.passed.is_none() => issues.push(HealthIssue::NoSmartStatus),
        SmartDetails::Other => {}
    }
    let hot = if rotational {
        HDD_HOT_CELSIUS
    } else {
        SSD_HOT_CELSIUS
    };
    if let Some(t) = report.temperature_celsius.filter(|t| *t >= hot) {
        issues.push(HealthIssue::HighTemperature(t));
    }
    Health::from_issues(
        issues,
        report.temperature_celsius,
        report.power_on_hours,
        attributes,
    )
}

/// Builds the issue for a non-zero ATA counter.
type IssueFor = fn(u64) -> HealthIssue;

fn ata_issues(ata: &AtaCounters, issues: &mut Vec<HealthIssue>, attrs: &mut Vec<HealthAttribute>) {
    let counters: [(&'static str, Option<u64>, IssueFor); 3] = [
        (
            "reallocatedSectors",
            ata.reallocated_sectors,
            HealthIssue::ReallocatedSectors,
        ),
        ("pendingSectors", ata.pending_sectors, HealthIssue::PendingSectors),
        (
            "offlineUncorrectable",
            ata.offline_uncorrectable,
            HealthIssue::OfflineUncorrectable,
        ),
    ];
    for (name, value, issue) in counters {
        let Some(value) = value else { continue };
        attrs.push(HealthAttribute { name, value });
        if value > 0 {
            issues.push(issue(value));
        }
    }
    issues.extend(ata.failing_now.iter().cloned().map(HealthIssue::AttributeFailing));
}

fn nvme_issues(log: &NvmeLog, issues: &mut Vec<HealthIssue>, attrs: &mut Vec<HealthAttribute>) {
    attrs.extend([
        HealthAttribute {
            name: "availableSpare",
            value: log.available_spare.into(),
        },
        HealthAttribute {
            name: "percentageUsed",
            value: log.percentage_used.into(),
        },
        HealthAttribute {
            name: "mediaErrors",
            value: log.media_errors,
        },
    ]);
    if log.critical_warning != 0 {
        issues.push(HealthIssue::NvmeCriticalWarning(log.critical_warning));
    }
    let threshold = match log.available_spare_threshold {
        0 => DEFAULT_SPARE_THRESHOLD,
        t => t,
    };
    if log.available_spare < threshold {
        issues.push(HealthIssue::LowSpare(log.available_spare));
    }
    if log.percentage_used >= WEAR_WARNING_PERCENT {
        issues.push(HealthIssue::WornOut(log.percentage_used));
    }
    if log.media_errors > 0 {
        issues.push(HealthIssue::MediaErrors(log.media_errors));
    }
}

#[cfg(test)]
mod tests {
    use super::super::HealthStatus;
    use super::*;

    fn ata(passed: bool, counters: AtaCounters, temp: i32, rotational: bool) -> Health {
        let data = SmartData::Supported(SmartReport {
            passed: Some(passed),
            temperature_celsius: Some(temp),
            power_on_hours: Some(100),
            details: SmartDetails::Ata(counters),
        });
        assess(&data, rotational)
    }

    fn nvme(log: NvmeLog) -> Health {
        // smartctl reports `passed: false` whenever a critical-warning bit is set.
        let passed = log.critical_warning == 0;
        assess(
            &SmartData::Supported(SmartReport {
                passed: Some(passed),
                temperature_celsius: Some(40),
                power_on_hours: Some(10),
                details: SmartDetails::Nvme(log),
            }),
            false,
        )
    }

    fn healthy_log() -> NvmeLog {
        NvmeLog {
            available_spare: 100,
            available_spare_threshold: 10,
            ..NvmeLog::default()
        }
    }

    fn zero_counters() -> AtaCounters {
        AtaCounters {
            reallocated_sectors: Some(0),
            pending_sectors: Some(0),
            offline_uncorrectable: Some(0),
            failing_now: vec![],
        }
    }

    #[test]
    fn clean_ata_is_healthy_with_counters_shown() {
        let h = ata(true, zero_counters(), 35, true);
        assert_eq!(h.status, HealthStatus::Healthy);
        assert_eq!(h.attributes.len(), 3);
        assert_eq!(h.temperature_celsius, Some(35));
        assert_eq!(h.power_on_hours, Some(100));
    }

    #[test]
    fn reallocated_pending_and_offline_are_warnings() {
        for c in [
            AtaCounters {
                reallocated_sectors: Some(8),
                ..zero_counters()
            },
            AtaCounters {
                pending_sectors: Some(1),
                ..zero_counters()
            },
            AtaCounters {
                offline_uncorrectable: Some(2),
                ..zero_counters()
            },
        ] {
            assert_eq!(ata(true, c, 30, true).status, HealthStatus::Warning);
        }
        let h = ata(
            true,
            AtaCounters {
                reallocated_sectors: Some(8),
                ..zero_counters()
            },
            30,
            true,
        );
        assert_eq!(h.issues, vec![HealthIssue::ReallocatedSectors(8)]);
    }

    #[test]
    fn failed_overall_or_attribute_is_failing() {
        assert_eq!(
            ata(false, zero_counters(), 30, true).status,
            HealthStatus::Failing
        );
        let c = AtaCounters {
            failing_now: vec!["Spin_Up_Time".into()],
            ..zero_counters()
        };
        assert_eq!(ata(true, c, 30, true).status, HealthStatus::Failing);
    }

    #[test]
    fn temperature_threshold_depends_on_the_kind_of_drive() {
        assert_eq!(ata(true, zero_counters(), 55, true).status, HealthStatus::Warning);
        assert_eq!(
            ata(true, zero_counters(), 55, false).status,
            HealthStatus::Healthy
        );
        assert_eq!(
            ata(true, zero_counters(), 70, false).status,
            HealthStatus::Warning
        );
    }

    #[test]
    fn healthy_nvme() {
        assert_eq!(nvme(healthy_log()).status, HealthStatus::Healthy);
    }

    #[test]
    fn nvme_critical_warning_bits() {
        let spare_bit = NvmeLog {
            critical_warning: 0b0001,
            ..healthy_log()
        };
        assert_eq!(nvme(spare_bit).status, HealthStatus::Warning);
        let hot_bit = NvmeLog {
            critical_warning: 0b0010,
            ..healthy_log()
        };
        let hot = nvme(hot_bit);
        assert_eq!(hot.status, HealthStatus::Warning);
        assert!(!hot.issues.contains(&HealthIssue::SmartFailed));
        let degraded = NvmeLog {
            critical_warning: 0b0100,
            ..healthy_log()
        };
        assert_eq!(nvme(degraded).status, HealthStatus::Failing);
        let read_only = NvmeLog {
            critical_warning: 0b1000,
            ..healthy_log()
        };
        assert_eq!(nvme(read_only).status, HealthStatus::Failing);
    }

    #[test]
    fn nvme_spare_wear_and_media_errors() {
        let low = NvmeLog {
            available_spare: 5,
            ..healthy_log()
        };
        assert_eq!(nvme(low).issues, vec![HealthIssue::LowSpare(5)]);
        let zero_threshold = NvmeLog {
            available_spare: 9,
            available_spare_threshold: 0,
            ..healthy_log()
        };
        assert_eq!(nvme(zero_threshold).status, HealthStatus::Warning);
        assert_eq!(
            nvme(NvmeLog {
                percentage_used: 89,
                ..healthy_log()
            })
            .status,
            HealthStatus::Healthy
        );
        assert_eq!(
            nvme(NvmeLog {
                percentage_used: 90,
                ..healthy_log()
            })
            .status,
            HealthStatus::Warning
        );
        assert_eq!(
            nvme(NvmeLog {
                percentage_used: 100,
                ..healthy_log()
            })
            .status,
            HealthStatus::Failing
        );
        assert_eq!(
            nvme(NvmeLog {
                media_errors: 3,
                ..healthy_log()
            })
            .status,
            HealthStatus::Warning
        );
    }

    #[test]
    fn unsupported_and_silent_devices_are_unknown() {
        let h = assess(&SmartData::NotSupported, false);
        assert_eq!(h.status, HealthStatus::Unknown);
        assert_eq!(h.issues, vec![HealthIssue::SmartUnsupported]);
        let silent = SmartData::Supported(SmartReport {
            passed: None,
            temperature_celsius: None,
            power_on_hours: None,
            details: SmartDetails::Other,
        });
        assert_eq!(assess(&silent, false).status, HealthStatus::Unknown);
    }
}
