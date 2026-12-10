use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::disks::{
    AtaCounters, Disk, NvmeLog, SmartData, SmartDetails, SmartReader, SmartReport, Transport,
};
use serde::Deserialize;
use tokio::sync::Semaphore;

use super::command::run;

/// A spinning disk in standby can take a while to answer.
const LIMIT: Duration = Duration::from_secs(60);
/// smartctl exit status bits 0-1: bad command line, or the device did not open.
/// The other bits report what it found and still come with full output.
const FATAL_BITS: i32 = 0b11;

/// Reads SMART with `smartctl --json=c --all`, one drive at a time.
#[derive(Debug)]
pub struct SmartctlReader {
    /// One smartctl at a time: repeated health requests queue up instead of
    /// forking a process each, and never compete with the monitor for the bus.
    one_at_a_time: Semaphore,
}

impl Default for SmartctlReader {
    fn default() -> Self {
        Self {
            one_at_a_time: Semaphore::new(1),
        }
    }
}

#[async_trait]
impl SmartReader for SmartctlReader {
    async fn read(&self, disk: &Disk) -> Result<SmartData, DomainError> {
        let _permit = self
            .one_at_a_time
            .acquire()
            .await
            .map_err(|e| DomainError::external("smartctl", e))?;
        let device = format!("/dev/{}", disk.name);
        match attempt(&device, None).await? {
            Attempt::Read(data) => Ok(data),
            // Many USB bridges only answer once told to speak SAT.
            Attempt::OpenFailed(_) if disk.transport == Transport::Usb => {
                match attempt(&device, Some("sat")).await? {
                    Attempt::Read(data) => Ok(data),
                    Attempt::OpenFailed(_) => Ok(SmartData::NotSupported),
                }
            }
            Attempt::OpenFailed(why) => Err(DomainError::external("smartctl", why)),
        }
    }
}

#[derive(Debug, PartialEq)]
enum Attempt {
    Read(SmartData),
    OpenFailed(String),
}

async fn attempt(device: &str, kind: Option<&str>) -> Result<Attempt, DomainError> {
    let mut args = vec!["--json=c", "--all"];
    if let Some(kind) = kind {
        args.extend(["-d", kind]);
    }
    args.push(device);
    let out = run("smartctl", args, LIMIT).await?;
    let code = out
        .code
        .ok_or_else(|| DomainError::external("smartctl", "ended by a signal"))?;
    decide(&out.stdout, code)
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Output {
    smartctl: Meta,
    smart_support: Option<Support>,
    smart_status: Option<Status>,
    temperature: Option<Temperature>,
    power_on_time: Option<PowerOn>,
    ata_smart_attributes: Option<AtaAttributes>,
    nvme_smart_health_information_log: Option<NvmeHealth>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Meta {
    messages: Vec<Message>,
}

#[derive(Deserialize)]
struct Message {
    string: String,
}

#[derive(Deserialize)]
struct Support {
    available: bool,
}

#[derive(Deserialize)]
struct Status {
    passed: bool,
}

#[derive(Deserialize)]
struct Temperature {
    current: i32,
}

#[derive(Deserialize)]
struct PowerOn {
    hours: u64,
}

#[derive(Deserialize)]
struct AtaAttributes {
    table: Vec<AtaAttribute>,
}

#[derive(Deserialize)]
struct AtaAttribute {
    id: u16,
    name: String,
    #[serde(default)]
    when_failed: String,
    raw: Raw,
}

#[derive(Deserialize)]
struct Raw {
    value: u64,
}

#[derive(Deserialize)]
struct NvmeHealth {
    critical_warning: u8,
    available_spare: u8,
    available_spare_threshold: u8,
    percentage_used: u8,
    media_errors: u64,
}

const REALLOCATED: u16 = 5;
const PENDING: u16 = 197;
const OFFLINE_UNCORRECTABLE: u16 = 198;

/// Interprets one smartctl run from its JSON and exit status.
fn decide(json: &[u8], code: i32) -> Result<Attempt, DomainError> {
    let parsed = serde_json::from_slice::<Output>(json);
    if code & FATAL_BITS != 0 {
        let why = match &parsed {
            Ok(out) => out
                .smartctl
                .messages
                .iter()
                .map(|m| m.string.as_str())
                .collect::<Vec<_>>()
                .join("; "),
            // smartctl older than 7.0 has no JSON and prints plain text.
            Err(_) => String::from_utf8_lossy(json).trim().to_owned(),
        };
        return Ok(Attempt::OpenFailed(why));
    }
    let out = parsed.map_err(|e| DomainError::external("smartctl output", e))?;
    if out.smart_support.as_ref().is_some_and(|s| !s.available) {
        return Ok(Attempt::Read(SmartData::NotSupported));
    }
    let details = if let Some(log) = out.nvme_smart_health_information_log {
        SmartDetails::Nvme(NvmeLog {
            critical_warning: log.critical_warning,
            available_spare: log.available_spare,
            available_spare_threshold: log.available_spare_threshold,
            percentage_used: log.percentage_used,
            media_errors: log.media_errors,
        })
    } else if let Some(attrs) = out.ata_smart_attributes {
        let raw = |id| attrs.table.iter().find(|a| a.id == id).map(|a| a.raw.value);
        SmartDetails::Ata(AtaCounters {
            reallocated_sectors: raw(REALLOCATED),
            pending_sectors: raw(PENDING),
            offline_uncorrectable: raw(OFFLINE_UNCORRECTABLE),
            failing_now: attrs
                .table
                .iter()
                .filter(|a| a.when_failed == "now")
                .map(|a| a.name.clone())
                .collect(),
        })
    } else if out.smart_status.is_none() && out.temperature.is_none() {
        return Ok(Attempt::Read(SmartData::NotSupported));
    } else {
        SmartDetails::Other
    };
    Ok(Attempt::Read(SmartData::Supported(SmartReport {
        passed: out.smart_status.map(|s| s.passed),
        temperature_celsius: out.temperature.map(|t| t.current),
        power_on_hours: out.power_on_time.map(|p| p.hours),
        details,
    })))
}

#[cfg(test)]
mod tests {
    use lar_domain::disks::{HealthIssue, HealthStatus, assess};

    use super::*;

    fn read(json: &str, code: i32) -> SmartData {
        match decide(json.as_bytes(), code).unwrap() {
            Attempt::Read(d) => d,
            Attempt::OpenFailed(why) => panic!("open failed: {why}"),
        }
    }

    fn ata_json(reallocated: u64, pending: u64, passed: bool) -> String {
        format!(
            r#"{{"json_format_version":[1,0],"smartctl":{{"version":[7,3],"exit_status":0}},
            "device":{{"name":"/dev/sda","type":"sat","protocol":"ATA"}},"model_name":"WDC WD40EFRX-68N32N0",
            "smart_support":{{"available":true,"enabled":true}},"smart_status":{{"passed":{passed}}},
            "ata_smart_attributes":{{"revision":16,"table":[
              {{"id":1,"name":"Raw_Read_Error_Rate","value":200,"worst":200,"thresh":51,"when_failed":"","raw":{{"value":0,"string":"0"}}}},
              {{"id":5,"name":"Reallocated_Sector_Ct","value":200,"worst":200,"thresh":140,"when_failed":"","raw":{{"value":{reallocated},"string":"{reallocated}"}}}},
              {{"id":194,"name":"Temperature_Celsius","value":115,"worst":100,"thresh":0,"when_failed":"","raw":{{"value":35,"string":"35"}}}},
              {{"id":197,"name":"Current_Pending_Sector","value":200,"worst":200,"thresh":0,"when_failed":"","raw":{{"value":{pending},"string":"{pending}"}}}},
              {{"id":198,"name":"Offline_Uncorrectable","value":100,"worst":253,"thresh":0,"when_failed":"","raw":{{"value":0,"string":"0"}}}}
            ]}},
            "power_on_time":{{"hours":31337}},"temperature":{{"current":35}}}}"#
        )
    }

    const NVME: &str = r#"{"json_format_version":[1,0],"smartctl":{"version":[7,3],"exit_status":0},
        "device":{"name":"/dev/nvme0","type":"nvme","protocol":"NVMe"},"model_name":"Samsung SSD 980 PRO 500GB",
        "smart_support":{"available":true,"enabled":true},"smart_status":{"passed":true,"nvme":{"value":0}},
        "nvme_smart_health_information_log":{"critical_warning":0,"temperature":41,"available_spare":100,
          "available_spare_threshold":10,"percentage_used":91,"data_units_read":123,"data_units_written":456,
          "power_on_hours":2500,"unsafe_shutdowns":12,"media_errors":0,"num_err_log_entries":0},
        "temperature":{"current":41},"power_on_time":{"hours":2500}}"#;

    /// An unknown USB bridge: smartctl refuses to open it (exit status 1 or 2).
    const USB_BRIDGE: &str = r#"{"json_format_version":[1,0],"smartctl":{"version":[7,3],"exit_status":1,
        "messages":[{"string":"/dev/sda: Unknown USB bridge [0x0781:0x5583 (0x100)]","severity":"error"},
                    {"string":"Please specify device type with the -d option.","severity":"error"}]}}"#;

    /// A USB stick reached with `-d sat` that has no SMART at all.
    const STICK_NO_SMART: &str = r#"{"json_format_version":[1,0],"smartctl":{"version":[7,3],"exit_status":4},
        "device":{"name":"/dev/sda","type":"sat","protocol":"ATA"},"smart_support":{"available":false}}"#;

    #[test]
    fn healthy_ata() {
        let data = read(&ata_json(0, 0, true), 0);
        let SmartData::Supported(r) = &data else { panic!() };
        assert_eq!(r.passed, Some(true));
        assert_eq!(r.temperature_celsius, Some(35));
        assert_eq!(r.power_on_hours, Some(31337));
        assert_eq!(assess(&data, true).status, HealthStatus::Healthy);
    }

    #[test]
    fn ata_with_reallocated_and_pending_sectors() {
        let data = read(&ata_json(8, 2, true), 0);
        let h = assess(&data, true);
        assert_eq!(h.status, HealthStatus::Warning);
        assert_eq!(
            h.issues,
            vec![HealthIssue::ReallocatedSectors(8), HealthIssue::PendingSectors(2)]
        );
    }

    #[test]
    fn failing_disk_still_parses_despite_status_bits() {
        // Bit 3 (disk failing) and bit 4 (prefail attribute) set: informational.
        let data = read(&ata_json(500, 0, false), 0b1_1000);
        assert_eq!(assess(&data, true).status, HealthStatus::Failing);
    }

    #[test]
    fn nvme_log() {
        let data = read(NVME, 0);
        let SmartData::Supported(SmartReport {
            details: SmartDetails::Nvme(log),
            ..
        }) = &data
        else {
            panic!("{data:?}")
        };
        assert_eq!(log.percentage_used, 91);
        let h = assess(&data, false);
        assert_eq!(h.status, HealthStatus::Warning);
        assert_eq!(h.issues, vec![HealthIssue::WornOut(91)]);
    }

    #[test]
    fn usb_bridge_needs_a_device_type() {
        let r = decide(USB_BRIDGE.as_bytes(), 1).unwrap();
        let Attempt::OpenFailed(why) = r else { panic!() };
        assert!(why.contains("-d option"));
    }

    #[test]
    fn device_without_smart() {
        assert_eq!(read(STICK_NO_SMART, 4), SmartData::NotSupported);
        assert_eq!(
            read(r#"{"smartctl":{"exit_status":0}}"#, 0),
            SmartData::NotSupported
        );
    }

    #[test]
    fn scsi_with_only_a_verdict() {
        let data = read(
            r#"{"smart_status":{"passed":true},"temperature":{"current":30}}"#,
            0,
        );
        assert_eq!(assess(&data, false).status, HealthStatus::Healthy);
    }

    #[test]
    fn non_json_is_an_error() {
        assert!(decide(b"smartctl 6.6 output", 0).is_err());
        let r = decide(b"smartctl 6.6: unrecognized option --json", 1).unwrap();
        assert_eq!(
            r,
            Attempt::OpenFailed("smartctl 6.6: unrecognized option --json".into())
        );
    }

    #[tokio::test]
    async fn missing_binary_is_unavailable() {
        // smartctl is not installed in the build container; where it is, skip.
        if std::process::Command::new("smartctl")
            .arg("--version")
            .output()
            .is_ok()
        {
            return;
        }
        let disk = Disk {
            name: lar_domain::disks::DiskName::parse("sda").unwrap(),
            model: None,
            serial: None,
            size_bytes: 1,
            transport: Transport::Sata,
            rotational: true,
            removable: false,
            partitions: vec![],
        };
        let e = SmartctlReader::default().read(&disk).await.unwrap_err();
        assert!(matches!(e, DomainError::Unavailable("smartctl")));
    }
}
