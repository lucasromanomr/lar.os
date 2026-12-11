//! Block-device inventory from current and older versions of `lsblk`.

use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::disks::{BlockDeviceProbe, Disk, DiskName, Partition, Transport};
use serde::Deserialize;

use super::command::{Finished, run};

// Put optional columns last: older lsblk reports the first column it cannot read.
const BASE_COLUMNS: &str =
    "NAME,TYPE,SIZE,MODEL,SERIAL,TRAN,ROTA,RM,FSTYPE,LABEL,UUID,MOUNTPOINT,MAJ:MIN,PATH";
const USAGE_COLUMNS: &str = ",FSSIZE,FSUSED";
const LIMIT: Duration = Duration::from_secs(10);

/// Lists disks with `lsblk --json --bytes`.
#[derive(Debug, Default)]
pub struct LsblkProbe;

#[async_trait]
impl BlockDeviceProbe for LsblkProbe {
    async fn disks(&self) -> Result<Vec<Disk>, DomainError> {
        let out = lsblk(&format!("{BASE_COLUMNS},MOUNTPOINTS{USAGE_COLUMNS}")).await?;
        if out.code == Some(0) {
            return parse(&out.stdout, &[]);
        }
        if !unknown_column(&out) {
            return Err(DomainError::external("lsblk", out.stderr));
        }
        let mut out = lsblk(&format!("{BASE_COLUMNS}{USAGE_COLUMNS}")).await?;
        if unknown_column(&out) {
            out = lsblk(BASE_COLUMNS).await?;
        }
        if out.code != Some(0) {
            return Err(DomainError::external("lsblk", out.stderr));
        }
        // The single MOUNTPOINT can hide a system mount behind a bind mount.
        parse(&out.stdout, &legacy_mounts().await?)
    }
}

async fn lsblk(columns: &str) -> Result<Finished, DomainError> {
    run("lsblk", ["--json", "--bytes", "--output", columns], LIMIT).await
}

fn unknown_column(out: &Finished) -> bool {
    out.code.is_some_and(|code| code != 0) && out.stderr.starts_with("lsblk: unknown column")
}

async fn legacy_mounts() -> Result<Vec<Mount>, DomainError> {
    let out = run(
        "findmnt",
        [
            "--json",
            "--list",
            "--nofsroot",
            "--output",
            "MAJ:MIN,SOURCE,TARGET",
        ],
        LIMIT,
    )
    .await?;
    if out.code != Some(0) {
        return Err(DomainError::external("findmnt", out.stderr));
    }
    let table: MountTable =
        serde_json::from_slice(&out.stdout).map_err(|e| DomainError::external("findmnt output", e))?;
    Ok(table.filesystems)
}

#[derive(Deserialize)]
struct Root {
    blockdevices: Vec<Device>,
}

#[derive(Deserialize)]
struct MountTable {
    filesystems: Vec<Mount>,
}

#[derive(Deserialize)]
struct Mount {
    #[serde(rename = "maj:min")]
    device: String,
    source: String,
    target: String,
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
    #[serde(rename = "maj:min")]
    device: Option<String>,
    path: Option<String>,
    mountpoint: Option<String>,
    /// Every mount of the device; `MOUNTPOINT` shows only one of them.
    #[serde(default)]
    mountpoints: Vec<Option<String>>,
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

/// An absolute mount point; `[SWAP]` and blanks are not places.
fn place(m: Option<String>) -> Option<PathBuf> {
    text(m).filter(|m| m.starts_with('/')).map(PathBuf::from)
}

/// Every mount of `d` and of the devices stacked on it (LVM, LUKS, RAID), so a
/// disk holding `/` through one of them is still recognised as the system disk.
fn all_mounts(d: &mut Device, mounts: &[Mount], into: &mut Vec<PathBuf>) {
    into.extend(d.mountpoints.drain(..).filter_map(place));
    // Btrfs subvolumes can use synthetic device numbers but share the source.
    into.extend(
        mounts
            .iter()
            .filter(|m| {
                Some(m.device.as_str()) == d.device.as_deref() || Some(m.source.as_str()) == d.path.as_deref()
            })
            .map(|m| PathBuf::from(&m.target)),
    );
    for mut child in std::mem::take(&mut d.children) {
        into.extend(place(child.mountpoint.take()));
        all_mounts(&mut child, mounts, into);
    }
}

fn partition(name: DiskName, mut d: Device, mounts: &[Mount]) -> Partition {
    let mount_point = place(d.mountpoint.take());
    let mut other_mounts = Vec::new();
    all_mounts(&mut d, mounts, &mut other_mounts);
    other_mounts.retain(|m| Some(m) != mount_point.as_ref());
    other_mounts.dedup();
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
        other_mounts,
    }
}

/// Turns `lsblk --json` output into disks. Devices whose names are not plain
/// kernel names (LVM, device mapper) are skipped.
fn parse(json: &[u8], mounts: &[Mount]) -> Result<Vec<Disk>, DomainError> {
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
        let (parts, stacked): (Vec<_>, Vec<_>) = std::mem::take(&mut d.children)
            .into_iter()
            .partition(|c| c.kind == "part");
        let mut partitions: Vec<Partition> = parts
            .into_iter()
            .filter_map(|c| Some(partition(DiskName::parse(&c.name).ok()?, c, mounts)))
            .collect();
        let transport = transport(d.tran.as_deref(), &d.name);
        let model = text(d.model.take());
        let serial = text(d.serial.take());
        let rotational = flag(d.rota.take());
        let removable = flag(d.rm.take());
        if partitions.is_empty() && text(d.fstype.clone()).is_some() {
            // Formatted without a partition table: the disk is its own partition.
            d.size = Some(Num::Number(size_bytes));
            d.children = stacked;
            partitions.push(partition(name.clone(), d, mounts));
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
#[path = "lsblk_probe_tests.rs"]
mod tests;
