use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::disks::{BlockDeviceProbe, Disk, DiskName, Partition, Transport};
use serde::Deserialize;

use super::command::run;

const COLUMNS: &str = "NAME,TYPE,SIZE,MODEL,SERIAL,TRAN,ROTA,RM,FSTYPE,LABEL,UUID,MOUNTPOINT,FSSIZE,FSUSED";
const LIMIT: Duration = Duration::from_secs(10);

/// Lists disks with `lsblk --json --bytes`.
#[derive(Debug, Default)]
pub struct LsblkProbe;

#[async_trait]
impl BlockDeviceProbe for LsblkProbe {
    async fn disks(&self) -> Result<Vec<Disk>, DomainError> {
        let out = run("lsblk", ["--json", "--bytes", "--output", COLUMNS], LIMIT).await?;
        if out.code != Some(0) {
            return Err(DomainError::external("lsblk", out.stderr));
        }
        parse(&out.stdout)
    }
}

#[derive(Deserialize)]
struct Root {
    blockdevices: Vec<Device>,
}

#[derive(Deserialize)]
struct Device {
    name: String,
    #[serde(rename = "type")]
    kind: String,
    size: Option<Num>,
    model: Option<String>,
    serial: Option<String>,
    tran: Option<String>,
    rota: Option<Flag>,
    rm: Option<Flag>,
    fstype: Option<String>,
    label: Option<String>,
    uuid: Option<String>,
    mountpoint: Option<String>,
    fssize: Option<Num>,
    fsused: Option<Num>,
    #[serde(default)]
    children: Vec<Device>,
}

/// Newer lsblk writes numbers, older ones strings.
#[derive(Deserialize)]
#[serde(untagged)]
enum Num {
    Number(u64),
    Text(String),
}

/// Newer lsblk writes `true`, older ones `"1"`.
#[derive(Deserialize)]
#[serde(untagged)]
enum Flag {
    Bool(bool),
    Number(u64),
    Text(String),
}

fn num(n: Option<Num>) -> Option<u64> {
    match n? {
        Num::Number(n) => Some(n),
        Num::Text(s) => s.trim().parse().ok(),
    }
}

fn flag(f: Option<Flag>) -> bool {
    match f {
        Some(Flag::Bool(b)) => b,
        Some(Flag::Number(n)) => n != 0,
        Some(Flag::Text(s)) => s.trim() == "1",
        None => false,
    }
}

/// Trimmed, `None` when blank.
fn text(s: Option<String>) -> Option<String> {
    s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

/// Memory, compressed swap, loop files and eMMC's hidden areas are not drives.
fn is_drive(name: &str) -> bool {
    let virtual_dev = ["zram", "ram", "loop"].iter().any(|p| name.starts_with(p));
    let emmc_area = name.starts_with("mmcblk") && (name.contains("boot") || name.contains("rpmb"));
    !virtual_dev && !emmc_area
}

fn transport(tran: Option<&str>, name: &str) -> Transport {
    match tran {
        Some("nvme") => Transport::Nvme,
        Some("sata" | "ata") => Transport::Sata,
        Some("usb") => Transport::Usb,
        Some("mmc") => Transport::Sd,
        _ if name.starts_with("nvme") => Transport::Nvme,
        _ if name.starts_with("mmcblk") => Transport::Sd,
        _ => Transport::Other,
    }
}

fn partition(name: DiskName, d: Device) -> Partition {
    let mount_point = text(d.mountpoint)
        .filter(|m| m.starts_with('/'))
        .map(PathBuf::from);
    let mounted = mount_point.is_some();
    Partition {
        name,
        fs_type: text(d.fstype),
        label: text(d.label),
        uuid: text(d.uuid),
        size_bytes: num(d.size).unwrap_or(0),
        total_bytes: num(d.fssize).filter(|_| mounted),
        used_bytes: num(d.fsused).filter(|_| mounted),
        mount_point,
    }
}

/// Turns `lsblk --json` output into disks. Devices whose names are not plain
/// kernel names (LVM, device mapper) are skipped.
fn parse(json: &[u8]) -> Result<Vec<Disk>, DomainError> {
    let root: Root = serde_json::from_slice(json).map_err(|e| DomainError::external("lsblk output", e))?;
    let mut disks = Vec::new();
    for mut d in root.blockdevices {
        let size_bytes = num(d.size.take()).unwrap_or(0);
        if d.kind != "disk" || size_bytes == 0 || !is_drive(&d.name) {
            continue;
        }
        let Ok(name) = DiskName::parse(&d.name) else {
            continue;
        };
        let mut partitions: Vec<Partition> = std::mem::take(&mut d.children)
            .into_iter()
            .filter(|c| c.kind == "part")
            .filter_map(|c| Some(partition(DiskName::parse(&c.name).ok()?, c)))
            .collect();
        let transport = transport(d.tran.as_deref(), &d.name);
        let model = text(d.model.take());
        let serial = text(d.serial.take());
        let rotational = flag(d.rota.take());
        let removable = flag(d.rm.take());
        if partitions.is_empty() && text(d.fstype.clone()).is_some() {
            // Formatted without a partition table: the disk is its own partition.
            d.size = Some(Num::Number(size_bytes));
            partitions.push(partition(name.clone(), d));
        }
        disks.push(Disk {
            name,
            model,
            serial,
            size_bytes,
            transport,
            rotational,
            removable,
            partitions,
        });
    }
    Ok(disks)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Raspberry Pi 5: NVMe boot disk, SD card, USB stick formatted without
    /// partitions, plus zram and the eMMC-style areas that must be skipped.
    const PI: &str = r#"{
   "blockdevices": [
      {"name":"zram0", "type":"disk", "size":2147483648, "model":null, "serial":null, "tran":null, "rota":false, "rm":false, "fstype":null, "label":null, "uuid":null, "mountpoint":"[SWAP]", "fssize":null, "fsused":null},
      {"name":"loop0", "type":"loop", "size":4096, "model":null, "serial":null, "tran":null, "rota":false, "rm":false, "fstype":"squashfs", "label":null, "uuid":null, "mountpoint":"/snap/core/1", "fssize":4096, "fsused":4096},
      {"name":"mmcblk0", "type":"disk", "size":31914983424, "model":null, "serial":"0x1234abcd", "tran":null, "rota":false, "rm":false, "fstype":null, "label":null, "uuid":null, "mountpoint":null, "fssize":null, "fsused":null,
         "children": [
            {"name":"mmcblk0p1", "type":"part", "size":536870912, "model":null, "serial":null, "tran":null, "rota":false, "rm":false, "fstype":"vfat", "label":"bootfs", "uuid":"4EF5-6F55", "mountpoint":null, "fssize":null, "fsused":null},
            {"name":"mmcblk0p2", "type":"part", "size":31373918208, "model":null, "serial":null, "tran":null, "rota":false, "rm":false, "fstype":"ext4", "label":"rootfs", "uuid":"ce208fd3-38a8-424a-87a2-cd44114eb820", "mountpoint":null, "fssize":null, "fsused":null}
         ]
      },
      {"name":"mmcblk0boot0", "type":"disk", "size":4194304, "model":null, "serial":null, "tran":null, "rota":false, "rm":false, "fstype":null, "label":null, "uuid":null, "mountpoint":null, "fssize":null, "fsused":null},
      {"name":"nvme0n1", "type":"disk", "size":512110190592, "model":"Samsung SSD 980 PRO 500GB              ", "serial":"S5GXNF0R123456", "tran":"nvme", "rota":false, "rm":false, "fstype":null, "label":null, "uuid":null, "mountpoint":null, "fssize":null, "fsused":null,
         "children": [
            {"name":"nvme0n1p1", "type":"part", "size":536870912, "model":null, "serial":null, "tran":"nvme", "rota":false, "rm":false, "fstype":"vfat", "label":"bootfs", "uuid":"91FE-7499", "mountpoint":"/boot/firmware", "fssize":535805952, "fsused":66158592},
            {"name":"nvme0n1p2", "type":"part", "size":511573319680, "model":null, "serial":null, "tran":"nvme", "rota":false, "rm":false, "fstype":"ext4", "label":"rootfs", "uuid":"56f80fa2-e005-4cca-86e6-19da1069914d", "mountpoint":"/", "fssize":502931951616, "fsused":21474836480}
         ]
      },
      {"name":"sda", "type":"disk", "size":61530439680, "model":"Ultra Fit", "serial":"4C530001230819104402", "tran":"usb", "rota":false, "rm":true, "fstype":"exfat", "label":"PENDRIVE", "uuid":"64A8-1F2B", "mountpoint":"/DATA/Volumes/PENDRIVE", "fssize":61513662464, "fsused":1048576},
      {"name":"sdb", "type":"disk", "size":0, "model":"Card Reader", "serial":null, "tran":"usb", "rota":false, "rm":true, "fstype":null, "label":null, "uuid":null, "mountpoint":null, "fssize":null, "fsused":null}
   ]
}"#;

    /// x86 box with an older lsblk: numbers and flags as strings, a SATA HDD
    /// with an LVM member whose children must be skipped.
    const X86: &str = r#"{
   "blockdevices": [
      {"name": "sda", "type": "disk", "size": "4000787030016", "model": "WDC WD40EFRX-68N32N0", "serial": "WD-WCC7K1234567", "tran": "sata", "rota": "1", "rm": "0", "fstype": null, "label": null, "uuid": null, "mountpoint": null, "fssize": null, "fsused": null,
         "children": [
            {"name": "sda1", "type": "part", "size": "4000785104896", "model": null, "serial": null, "tran": null, "rota": "1", "rm": "0", "fstype": "LVM2_member", "label": null, "uuid": "abc", "mountpoint": null, "fssize": null, "fsused": null,
               "children": [
                  {"name": "vg0-data", "type": "lvm", "size": "4000783007744", "model": null, "serial": null, "tran": null, "rota": "1", "rm": "0", "fstype": "ext4", "label": null, "uuid": "def", "mountpoint": "/srv", "fssize": "3936818806784", "fsused": "1000000000"}
               ]
            }
         ]
      },
      {"name": "sr0", "type": "rom", "size": "1073741312", "model": "DVD-RAM", "serial": null, "tran": "sata", "rota": "1", "rm": "1", "fstype": null, "label": null, "uuid": null, "mountpoint": null, "fssize": null, "fsused": null}
   ]
}"#;

    #[test]
    fn parses_a_pi_with_nvme_sd_and_usb() {
        let disks = parse(PI.as_bytes()).unwrap();
        let names: Vec<_> = disks.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["mmcblk0", "nvme0n1", "sda"]);

        let card = &disks[0];
        assert_eq!(card.transport, Transport::Sd);
        assert!(!card.has_smart());
        assert_eq!(card.partitions.len(), 2);

        let nvme = &disks[1];
        assert_eq!(nvme.transport, Transport::Nvme);
        assert_eq!(nvme.model.as_deref(), Some("Samsung SSD 980 PRO 500GB"));
        assert_eq!(nvme.size_bytes, 512_110_190_592);
        let root = &nvme.partitions[1];
        assert_eq!(root.mount_point.as_deref(), Some(std::path::Path::new("/")));
        assert_eq!(root.total_bytes, Some(502_931_951_616));
        assert_eq!(root.used_bytes, Some(21_474_836_480));
        assert!(nvme.holds_any(&["/var/lib/lar".into()]));

        let stick = &disks[2];
        assert_eq!(stick.transport, Transport::Usb);
        assert!(stick.removable && stick.is_external());
        assert_eq!(
            stick.partitions.len(),
            1,
            "whole-disk filesystem becomes its own partition"
        );
        let p = &stick.partitions[0];
        assert_eq!(p.name.as_str(), "sda");
        assert_eq!(p.label.as_deref(), Some("PENDRIVE"));
        assert_eq!(p.size_bytes, 61_530_439_680);
        assert_eq!(p.used_bytes, Some(1_048_576));
    }

    #[test]
    fn parses_old_lsblk_text_values() {
        let disks = parse(X86.as_bytes()).unwrap();
        assert_eq!(disks.len(), 1, "the DVD drive is not a disk");
        let hdd = &disks[0];
        assert_eq!(hdd.transport, Transport::Sata);
        assert!(hdd.rotational);
        assert!(!hdd.removable);
        assert_eq!(hdd.size_bytes, 4_000_787_030_016);
        assert_eq!(hdd.partitions.len(), 1);
        assert_eq!(hdd.partitions[0].fs_type.as_deref(), Some("LVM2_member"));
        assert!(hdd.partitions[0].filesystem().is_none());
    }

    #[test]
    fn unmounted_partitions_have_no_usage() {
        let json = r#"{"blockdevices":[{"name":"sdc","type":"disk","size":10,"tran":"usb","rota":false,"rm":true,
            "children":[{"name":"sdc1","type":"part","size":9,"fstype":"ext4","mountpoint":null,"fssize":9,"fsused":1}]}]}"#;
        let disks = parse(json.as_bytes()).unwrap();
        let p = &disks[0].partitions[0];
        assert_eq!(
            (p.mount_point.as_ref(), p.total_bytes, p.used_bytes),
            (None, None, None)
        );
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(parse(b"lsblk: unknown column").is_err());
    }
}
