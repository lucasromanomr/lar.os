use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::system::{CpuUsage, DiskUsage, MemoryUsage, MetricsProbe, NetworkRate, SystemMetrics};
use tokio::sync::Mutex;

/// Filesystems that hold real data; everything else in /proc/mounts is virtual.
const REAL_FS: &[&str] = &[
    "btrfs", "exfat", "ext2", "ext3", "ext4", "f2fs", "fuseblk", "ntfs", "ntfs3", "vfat", "xfs", "zfs",
];

/// Samples CPU, memory, disks, network and temperature from `/proc` and `/sys`.
/// Keeps the previous sample so CPU and network figures are rates, not totals.
#[derive(Debug)]
pub struct ProcfsMetricsProbe {
    proc_root: PathBuf,
    sys_root: PathBuf,
    previous: Arc<Mutex<Option<Sample>>>,
}

impl Default for ProcfsMetricsProbe {
    fn default() -> Self {
        Self::with_roots("/proc", "/sys")
    }
}

impl ProcfsMetricsProbe {
    /// Points the probe at other roots, for tests or a container with the host's /proc and /sys mounted.
    pub fn with_roots(proc_root: impl Into<PathBuf>, sys_root: impl Into<PathBuf>) -> Self {
        Self {
            proc_root: proc_root.into(),
            sys_root: sys_root.into(),
            previous: Arc::new(Mutex::new(None)),
        }
    }
}

#[async_trait]
impl MetricsProbe for ProcfsMetricsProbe {
    async fn metrics(&self) -> Result<SystemMetrics, DomainError> {
        // Calls take turns so each one compares against the sample just before it.
        // The guard moves into the blocking task: if the caller is cancelled, the
        // sample still lands and the next call waits for it instead of overlapping.
        let mut previous = self.previous.clone().lock_owned().await;
        let (proc_root, sys_root) = (self.proc_root.clone(), self.sys_root.clone());
        tokio::task::spawn_blocking(move || {
            let (metrics, sample) = measure(&proc_root, &sys_root, previous.take())?;
            *previous = Some(sample);
            Ok(metrics)
        })
        .await
        .map_err(|e| DomainError::external("metrics sampler", e))?
    }
}

/// Counters kept between calls.
#[derive(Debug)]
struct Sample {
    at: Instant,
    cpu: Vec<CpuTimes>,
    net: Vec<NetCounters>,
}

/// Jiffies of one `cpu` line in /proc/stat; idle includes iowait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CpuTimes {
    pub total: u64,
    pub idle: u64,
}

#[derive(Debug, PartialEq, Eq)]
struct NetCounters {
    interface: String,
    rx: u64,
    tx: u64,
}

#[derive(Debug, PartialEq, Eq)]
struct Mount {
    device: String,
    mount_point: String,
    fs_type: String,
}

fn measure(
    proc_root: &Path,
    sys_root: &Path,
    prev: Option<Sample>,
) -> Result<(SystemMetrics, Sample), DomainError> {
    let cpu = parse_cpu_times(&read("cpu", &proc_root.join("stat"))?);
    if cpu.is_empty() {
        return Err(bad("cpu"));
    }
    let memory = parse_memory(&read("memory", &proc_root.join("meminfo"))?)?;
    let net = parse_net_dev(&read("network", &proc_root.join("net/dev"))?);
    let mounts = parse_mounts(&read("mounts", &proc_root.join("mounts"))?);
    let at = Instant::now();

    let (prev_cpu, prev_net, elapsed) = match &prev {
        Some(p) => (p.cpu.as_slice(), p.net.as_slice(), at - p.at),
        None => (&[][..], &[][..], Duration::ZERO),
    };
    let metrics = SystemMetrics {
        cpu: cpu_usage(prev_cpu, &cpu),
        memory,
        disks: mounts.into_iter().filter_map(disk_usage).collect(),
        network: net_rates(prev_net, &net, elapsed),
        temperature_celsius: max_temperature(&sys_root.join("class/thermal")),
    };
    Ok((metrics, Sample { at, cpu, net }))
}

fn read(what: &'static str, path: &Path) -> Result<String, DomainError> {
    std::fs::read_to_string(path).map_err(|e| DomainError::Read {
        what,
        reason: e.to_string(),
    })
}

pub(super) fn bad(what: &'static str) -> DomainError {
    DomainError::Read {
        what,
        reason: "unexpected format".into(),
    }
}

/// `part / whole` as a percentage with one decimal; zero `whole` reads as 0.
pub(super) fn percent(part: u64, whole: u64) -> f32 {
    if whole == 0 {
        return 0.0;
    }
    ((part as f64 / whole as f64 * 1000.0).round() / 10.0) as f32
}

/// The aggregate `cpu` line first, then one per core, in /proc/stat order.
pub(super) fn parse_cpu_times(raw: &str) -> Vec<CpuTimes> {
    raw.lines()
        .filter(|l| l.starts_with("cpu"))
        .map(|l| {
            // user nice system idle iowait irq softirq steal; guest time is already in user.
            let f: Vec<u64> = l
                .split_whitespace()
                .skip(1)
                .take(8)
                .map(|v| v.parse().unwrap_or(0))
                .collect();
            let at = |i: usize| f.get(i).copied().unwrap_or(0);
            CpuTimes {
                total: f.iter().sum(),
                idle: at(3) + at(4),
            }
        })
        .collect()
}

fn cpu_usage(prev: &[CpuTimes], cur: &[CpuTimes]) -> CpuUsage {
    let mut percents = cur.iter().enumerate().map(|(i, c)| {
        prev.get(i).map_or(0.0, |p| {
            let total = c.total.saturating_sub(p.total);
            let idle = c.idle.saturating_sub(p.idle).min(total);
            percent(total - idle, total)
        })
    });
    CpuUsage {
        total_percent: percents.next().unwrap_or(0.0),
        per_core_percent: percents.collect(),
    }
}

fn parse_memory(raw: &str) -> Result<MemoryUsage, DomainError> {
    let kib = |key: &str| {
        raw.lines().find_map(|l| {
            let v = l.strip_prefix(key)?.trim().strip_suffix("kB")?.trim();
            v.parse::<u64>().ok().map(|v| v * 1024)
        })
    };
    let (Some(total), Some(available)) = (kib("MemTotal:"), kib("MemAvailable:")) else {
        return Err(bad("memory"));
    };
    let swap_total = kib("SwapTotal:").unwrap_or(0);
    Ok(MemoryUsage {
        total_bytes: total,
        used_bytes: total.saturating_sub(available),
        swap_total_bytes: swap_total,
        swap_used_bytes: swap_total.saturating_sub(kib("SwapFree:").unwrap_or(0)),
    })
}

fn parse_net_dev(raw: &str) -> Vec<NetCounters> {
    raw.lines()
        .skip(2)
        .filter_map(|l| {
            let (name, counters) = l.split_once(':')?;
            let interface = name.trim();
            if interface == "lo" {
                return None;
            }
            let mut f = counters.split_whitespace().map(str::parse::<u64>);
            let rx = f.next()?.ok()?;
            let tx = f.nth(7)?.ok()?;
            Some(NetCounters {
                interface: interface.to_owned(),
                rx,
                tx,
            })
        })
        .collect()
}

fn net_rates(prev: &[NetCounters], cur: &[NetCounters], elapsed: Duration) -> Vec<NetworkRate> {
    let secs = elapsed.as_secs_f64();
    let rate = |now: u64, before: u64| {
        // A counter that went back (interface reset) gives 0 for this sample.
        if secs > 0.0 {
            (now.saturating_sub(before) as f64 / secs).round() as u64
        } else {
            0
        }
    };
    cur.iter()
        .map(|c| {
            let before = prev.iter().find(|p| p.interface == c.interface);
            NetworkRate {
                interface: c.interface.clone(),
                rx_bytes_per_sec: before.map_or(0, |p| rate(c.rx, p.rx)),
                tx_bytes_per_sec: before.map_or(0, |p| rate(c.tx, p.tx)),
            }
        })
        .collect()
}

/// Real filesystems only, each device once (its first mount point).
fn parse_mounts(raw: &str) -> Vec<Mount> {
    let mut mounts: Vec<Mount> = Vec::new();
    for line in raw.lines() {
        let mut f = line.split_whitespace();
        let (Some(device), Some(mount_point), Some(fs_type)) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        let device = unescape(device);
        if !REAL_FS.contains(&fs_type) || mounts.iter().any(|m| m.device == device) {
            continue;
        }
        mounts.push(Mount {
            device,
            mount_point: unescape(mount_point),
            fs_type: fs_type.to_owned(),
        });
    }
    mounts
}

/// Undoes the kernel's octal escapes in /proc/mounts (`\040` is a space).
fn unescape(field: &str) -> String {
    let bytes = field.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let code = bytes
            .get(i + 1..i + 4)
            .filter(|_| bytes[i] == b'\\')
            .and_then(|d| std::str::from_utf8(d).ok())
            .and_then(|d| u8::from_str_radix(d, 8).ok());
        match code {
            Some(b) => {
                out.push(b);
                i += 4;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Sizes from statvfs; a mount point that does not answer is left out.
fn disk_usage(m: Mount) -> Option<DiskUsage> {
    let s = rustix::fs::statvfs(m.mount_point.as_str()).ok()?;
    Some(DiskUsage {
        total_bytes: s.f_blocks.saturating_mul(s.f_frsize),
        used_bytes: s.f_blocks.saturating_sub(s.f_bfree).saturating_mul(s.f_frsize),
        mount_point: m.mount_point,
        device: m.device,
        fs_type: m.fs_type,
    })
}

/// Hottest `thermal_zone*/temp` (millidegrees), rounded to one decimal.
fn max_temperature(thermal_dir: &Path) -> Option<f32> {
    std::fs::read_dir(thermal_dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("thermal_zone"))
        .filter_map(|e| std::fs::read_to_string(e.path().join("temp")).ok())
        .filter_map(|raw| raw.trim().parse::<i64>().ok())
        .max()
        .map(|milli| ((milli as f64 / 100.0).round() / 10.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAT_A: &str = "cpu  100 0 100 800 0 0 0 0 0 0\ncpu0 50 0 50 400 0 0 0 0 0 0\ncpu1 50 0 50 400 0 0 0 0 0 0\nintr 1 2 3\n";
    const STAT_B: &str = "cpu  200 0 200 1000 0 0 0 0 0 0\ncpu0 150 0 50 500 0 0 0 0 0 0\ncpu1 50 0 100 500 50 0 0 0 0 0\nintr 1 2 3\n";
    const NET_A: &str = "Inter-|   Receive  |  Transmit\n face |bytes packets errs drop fifo frame compressed multicast|bytes packets\n    lo: 999 1 0 0 0 0 0 0 999 1 0 0 0 0 0 0\n  eth0: 1000 10 0 0 0 0 0 0 2000 20 0 0 0 0 0 0\n";
    const NET_B: &str = "Inter-|   Receive  |  Transmit\n face |bytes packets errs drop fifo frame compressed multicast|bytes packets\n    lo: 9999 1 0 0 0 0 0 0 9999 1 0 0 0 0 0 0\n  eth0: 3000 10 0 0 0 0 0 0 2500 20 0 0 0 0 0 0\n";
    const MEMINFO: &str = "MemTotal:  8000 kB\nMemFree: 1000 kB\nMemAvailable: 6000 kB\nSwapTotal: 2000 kB\nSwapFree: 1500 kB\n";

    #[test]
    fn cpu_percent_comes_from_deltas() {
        let first = cpu_usage(&[], &parse_cpu_times(STAT_A));
        assert_eq!(first.total_percent, 0.0);
        assert_eq!(first.per_core_percent, [0.0, 0.0]);

        let usage = cpu_usage(&parse_cpu_times(STAT_A), &parse_cpu_times(STAT_B));
        // total: +400 jiffies, +200 idle; cpu1: +200, +150 idle+iowait.
        assert_eq!(usage.total_percent, 50.0);
        assert_eq!(usage.per_core_percent, [50.0, 25.0]);
    }

    #[test]
    fn memory_and_swap() {
        let m = parse_memory(MEMINFO).unwrap();
        assert_eq!(m.total_bytes, 8000 * 1024);
        assert_eq!(m.used_bytes, 2000 * 1024);
        assert_eq!(m.swap_total_bytes, 2000 * 1024);
        assert_eq!(m.swap_used_bytes, 500 * 1024);
        assert!(parse_memory("MemTotal: 1 kB\n").is_err());
    }

    #[test]
    fn network_rates_skip_loopback_and_resets() {
        let a = parse_net_dev(NET_A);
        assert_eq!(a.len(), 1);
        let rates = net_rates(&a, &parse_net_dev(NET_B), Duration::from_secs(2));
        assert_eq!(
            rates,
            [NetworkRate {
                interface: "eth0".into(),
                rx_bytes_per_sec: 1000,
                tx_bytes_per_sec: 250,
            }]
        );
        let reset = net_rates(&parse_net_dev(NET_B), &a, Duration::from_secs(2));
        assert_eq!(reset[0].rx_bytes_per_sec, 0);
        assert_eq!(net_rates(&[], &a, Duration::ZERO)[0].tx_bytes_per_sec, 0);
    }

    #[test]
    fn mounts_keep_real_filesystems_once() {
        let raw = "\
/dev/root / ext4 rw 0 0
proc /proc proc rw 0 0
tmpfs /run tmpfs rw 0 0
overlay /var/lib/docker/overlay2/x/merged overlay rw 0 0
/dev/root /var/lib/docker ext4 rw 0 0
/dev/sda1 /mnt/my\\040disk exfat rw 0 0
";
        let mounts = parse_mounts(raw);
        let points: Vec<_> = mounts.iter().map(|m| m.mount_point.as_str()).collect();
        assert_eq!(points, ["/", "/mnt/my disk"]);
        assert_eq!(mounts[1].fs_type, "exfat");
    }

    #[test]
    fn unescape_leaves_plain_text_alone() {
        assert_eq!(unescape("/a\\134b\\040c"), "/a\\b c");
        assert_eq!(unescape("/trailing\\04"), "/trailing\\04");
    }

    #[tokio::test]
    async fn samples_a_fake_tree() {
        let dir = tempfile::tempdir().unwrap();
        let proc_root = dir.path().join("proc");
        let sys_root = dir.path().join("sys");
        std::fs::create_dir_all(proc_root.join("net")).unwrap();
        for (zone, milli) in [("thermal_zone0", "48312\n"), ("thermal_zone1", "51000\n")] {
            std::fs::create_dir_all(sys_root.join("class/thermal").join(zone)).unwrap();
            std::fs::write(sys_root.join("class/thermal").join(zone).join("temp"), milli).unwrap();
        }
        std::fs::write(proc_root.join("stat"), STAT_A).unwrap();
        std::fs::write(proc_root.join("meminfo"), MEMINFO).unwrap();
        std::fs::write(proc_root.join("net/dev"), NET_A).unwrap();
        let data = dir.path().display();
        std::fs::write(
            proc_root.join("mounts"),
            format!("/dev/sda1 {data} ext4 rw 0 0\n/dev/sdb1 /does/not/exist xfs rw 0 0\n"),
        )
        .unwrap();

        let probe = ProcfsMetricsProbe::with_roots(&proc_root, &sys_root);
        let first = probe.metrics().await.unwrap();
        assert_eq!(first.cpu.total_percent, 0.0);
        assert_eq!(first.temperature_celsius, Some(51.0));
        assert_eq!(first.disks.len(), 1);
        assert_eq!(first.disks[0].device, "/dev/sda1");
        assert!(first.disks[0].total_bytes >= first.disks[0].used_bytes);
        assert!(first.disks[0].total_bytes > 0);

        std::fs::write(proc_root.join("stat"), STAT_B).unwrap();
        std::fs::write(proc_root.join("net/dev"), NET_B).unwrap();
        let second = probe.metrics().await.unwrap();
        assert_eq!(second.cpu.total_percent, 50.0);
        assert!(second.network[0].rx_bytes_per_sec > 0);

        std::fs::remove_dir_all(&sys_root).unwrap();
        assert_eq!(probe.metrics().await.unwrap().temperature_celsius, None);
    }
}
