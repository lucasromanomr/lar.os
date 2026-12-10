use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::power::{MeterValue, PowerMeter, PowerSource};
use tokio::sync::Mutex;

/// Wait between the two reads of the very first reading.
const WARM_UP: Duration = Duration::from_millis(200);

/// Busy and total CPU time from the `cpu` line of `/proc/stat`, in jiffies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CpuTimes {
    total: u64,
    idle: u64,
}

/// No power meter: reports the share of busy CPU time since the last read,
/// which the estimate turns into watts.
#[derive(Debug)]
pub struct CpuLoadMeter {
    stat: PathBuf,
    /// Async lock: the first read waits `WARM_UP` while holding it.
    previous: Mutex<Option<CpuTimes>>,
}

impl CpuLoadMeter {
    /// Reads `<proc_root>/stat`.
    pub fn new(proc_root: impl Into<PathBuf>) -> Self {
        Self {
            stat: proc_root.into().join("stat"),
            previous: Mutex::new(None),
        }
    }

    async fn times(&self) -> Result<CpuTimes, DomainError> {
        let text = tokio::fs::read_to_string(&self.stat)
            .await
            .map_err(|e| DomainError::Read {
                what: "CPU times",
                reason: e.to_string(),
            })?;
        parse_cpu_line(&text).ok_or_else(|| DomainError::Read {
            what: "CPU times",
            reason: "no cpu line in /proc/stat".into(),
        })
    }
}

#[async_trait]
impl PowerMeter for CpuLoadMeter {
    fn source(&self) -> PowerSource {
        PowerSource::Estimate
    }

    async fn read(&self) -> Result<MeterValue, DomainError> {
        let mut previous = self.previous.lock().await;
        let before = match previous.take() {
            Some(t) => t,
            None => {
                let first = self.times().await?;
                tokio::time::sleep(WARM_UP).await;
                first
            }
        };
        let after = self.times().await?;
        *previous = Some(after);
        Ok(MeterValue::CpuBusy(busy_fraction(before, after)))
    }
}

/// The aggregate `cpu ` line: user nice system idle iowait irq softirq steal.
/// Idle includes iowait; guest time is already inside user and nice.
fn parse_cpu_line(stat: &str) -> Option<CpuTimes> {
    let line = stat.lines().find(|l| l.starts_with("cpu "))?;
    let fields: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    if fields.len() < 5 {
        return None;
    }
    Some(CpuTimes {
        total: fields.iter().sum(),
        idle: fields[3] + fields[4],
    })
}

/// Busy share between two samples, 0..=1; 0 when no time passed or counters went back.
fn busy_fraction(before: CpuTimes, after: CpuTimes) -> f64 {
    let total = after.total.saturating_sub(before.total);
    let idle = after.idle.saturating_sub(before.idle);
    if total == 0 {
        return 0.0;
    }
    // Jiffy counts stay far below 2^53.
    #[allow(clippy::cast_precision_loss)]
    let busy = total.saturating_sub(idle) as f64 / total as f64;
    busy.clamp(0.0, 1.0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_aggregate_line() {
        let stat = "cpu  100 0 50 800 50 0 0 0 0 0\ncpu0 50 0 25 400 25 0 0 0 0 0\nintr 1\n";
        assert_eq!(
            parse_cpu_line(stat),
            Some(CpuTimes {
                total: 1000,
                idle: 850
            })
        );
        assert_eq!(parse_cpu_line("cpu0 1 2 3 4 5\n"), None);
        assert_eq!(parse_cpu_line("cpu  1 2 x 4 5\n"), None);
        assert_eq!(parse_cpu_line("cpu  1 2 3\n"), None);
    }

    #[test]
    fn busy_share_between_samples() {
        let a = CpuTimes {
            total: 1000,
            idle: 800,
        };
        let b = CpuTimes {
            total: 1100,
            idle: 825,
        };
        assert!((busy_fraction(a, b) - 0.75).abs() < 1e-9);
        assert_eq!(busy_fraction(a, a), 0.0);
        assert_eq!(busy_fraction(b, a), 0.0, "counters going back read as idle");
    }

    #[tokio::test]
    async fn reads_from_a_fake_proc() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("stat"), "cpu  100 0 100 800 0 0 0 0\n").unwrap();
        let meter = CpuLoadMeter::new(root.path());
        assert_eq!(meter.read().await.unwrap(), MeterValue::CpuBusy(0.0));
        std::fs::write(root.path().join("stat"), "cpu  150 0 150 900 0 0 0 0\n").unwrap();
        assert_eq!(meter.read().await.unwrap(), MeterValue::CpuBusy(0.5));
        assert!(CpuLoadMeter::new(root.path().join("nope")).read().await.is_err());
    }
}
