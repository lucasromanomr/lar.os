use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::power::{MeterValue, PowerMeter, PowerSource};
use tokio::sync::Mutex;

/// Wait between the two counter reads of the very first reading.
const WARM_UP: Duration = Duration::from_millis(200);

/// One top-level RAPL domain (a CPU package).
#[derive(Debug, Clone)]
struct Zone {
    energy: PathBuf,
    /// Value at which `energy_uj` wraps back to 0.
    max_range: u64,
}

/// Intel/AMD CPU package power from the RAPL counters in `/sys/class/powercap`.
/// Power is the energy counter delta over the time between two reads.
#[derive(Debug)]
pub struct RaplMeter {
    zones: Vec<Zone>,
    /// Counters and time of the previous read. An async lock: the first read
    /// waits (`WARM_UP`) while holding it, so concurrent reads take turns.
    previous: Mutex<Option<(Instant, Vec<u64>)>>,
}

impl RaplMeter {
    /// Finds the top-level package domains (`intel-rapl:N`) under `root` with a
    /// readable counter. `None` when there are none (no RAPL on this machine).
    pub async fn discover(root: &Path) -> Option<Self> {
        let mut dir = tokio::fs::read_dir(root).await.ok()?;
        let mut zones = Vec::new();
        while let Ok(Some(entry)) = dir.next_entry().await {
            let name = entry.file_name();
            let Some(index) = name.to_str().and_then(|n| n.strip_prefix("intel-rapl:")) else {
                continue;
            };
            // Sub-zones (`intel-rapl:0:1`) are already inside their package.
            if index.is_empty() || !index.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let path = entry.path();
            let energy = path.join("energy_uj");
            if read_u64(&energy).await.is_err() {
                continue;
            }
            let max_range = read_u64(&path.join("max_energy_range_uj"))
                .await
                .unwrap_or(u64::MAX);
            zones.push(Zone { energy, max_range });
        }
        zones.sort_by(|a, b| a.energy.cmp(&b.energy));
        (!zones.is_empty()).then(|| Self {
            zones,
            previous: Mutex::new(None),
        })
    }

    async fn counters(&self) -> Result<Vec<u64>, DomainError> {
        let mut values = Vec::with_capacity(self.zones.len());
        for z in &self.zones {
            values.push(read_u64(&z.energy).await?);
        }
        Ok(values)
    }
}

#[async_trait]
impl PowerMeter for RaplMeter {
    fn source(&self) -> PowerSource {
        PowerSource::Rapl
    }

    async fn read(&self) -> Result<MeterValue, DomainError> {
        let mut previous = self.previous.lock().await;
        let (then, before) = match previous.take() {
            Some(p) => p,
            None => {
                let first = (Instant::now(), self.counters().await?);
                tokio::time::sleep(WARM_UP).await;
                first
            }
        };
        let now = Instant::now();
        let after = self.counters().await?;
        let total_uj: u64 = self
            .zones
            .iter()
            .zip(before.iter().zip(&after))
            .map(|(z, (b, a))| counter_delta(*b, *a, z.max_range))
            .sum();
        *previous = Some((now, after));
        Ok(MeterValue::Watts(watts(total_uj, now.duration_since(then))))
    }
}

/// Energy between two counter values, allowing one wrap at `max_range`.
fn counter_delta(before: u64, after: u64, max_range: u64) -> u64 {
    if after >= before {
        after - before
    } else {
        max_range.saturating_sub(before).saturating_add(after)
    }
}

/// Microjoules over a duration, in watts; 0 for an empty duration.
fn watts(microjoules: u64, elapsed: Duration) -> f64 {
    let secs = elapsed.as_secs_f64();
    if secs <= 0.0 {
        return 0.0;
    }
    // Precision loss only above 2^53 µJ (about 285 years at 1 kW).
    #[allow(clippy::cast_precision_loss)]
    let joules = microjoules as f64 / 1_000_000.0;
    joules / secs
}

async fn read_u64(path: &Path) -> Result<u64, DomainError> {
    let text = tokio::fs::read_to_string(path)
        .await
        .map_err(|e| DomainError::Read {
            what: "RAPL counter",
            reason: format!("{}: {e}", path.display()),
        })?;
    text.trim().parse().map_err(|_| DomainError::Read {
        what: "RAPL counter",
        reason: format!("{}: not a number", path.display()),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn deltas_handle_the_wrap() {
        assert_eq!(counter_delta(100, 250, 1000), 150);
        assert_eq!(counter_delta(900, 50, 1000), 150);
        assert_eq!(counter_delta(5, 5, 1000), 0);
        assert_eq!(counter_delta(2000, 10, 1000), 10, "bogus max does not underflow");
    }

    #[test]
    fn microjoules_per_second_are_watts() {
        assert!((watts(15_000_000, Duration::from_secs(1)) - 15.0).abs() < 1e-9);
        assert!((watts(5_000_000, Duration::from_millis(500)) - 10.0).abs() < 1e-9);
        assert_eq!(watts(1, Duration::ZERO), 0.0);
    }

    fn zone(root: &Path, name: &str, energy: u64, max: Option<u64>) {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("energy_uj"), format!("{energy}\n")).unwrap();
        if let Some(max) = max {
            std::fs::write(dir.join("max_energy_range_uj"), format!("{max}\n")).unwrap();
        }
    }

    #[tokio::test]
    async fn finds_packages_only() {
        let root = tempfile::tempdir().unwrap();
        assert!(RaplMeter::discover(root.path()).await.is_none());
        assert!(RaplMeter::discover(&root.path().join("missing")).await.is_none());
        zone(root.path(), "intel-rapl:0", 1, Some(10));
        zone(root.path(), "intel-rapl:0:0", 1, Some(10));
        zone(root.path(), "intel-rapl-mmio:0", 1, Some(10));
        zone(root.path(), "intel-rapl:1", 1, None);
        std::fs::create_dir_all(root.path().join("intel-rapl:2")).unwrap(); // no counter
        let meter = RaplMeter::discover(root.path()).await.unwrap();
        assert_eq!(meter.zones.len(), 2);
        assert_eq!(meter.zones[0].max_range, 10);
        assert_eq!(meter.zones[1].max_range, u64::MAX);
    }

    #[tokio::test]
    async fn reads_power_from_counter_deltas_across_a_wrap() {
        let root = tempfile::tempdir().unwrap();
        zone(
            root.path(),
            "intel-rapl:0",
            262_142_928_850,
            Some(262_143_328_850),
        );
        let meter = RaplMeter::discover(root.path()).await.unwrap();
        // First read: two reads WARM_UP apart, counter unchanged.
        assert_eq!(meter.read().await.unwrap(), MeterValue::Watts(0.0));
        tokio::time::sleep(Duration::from_millis(100)).await;
        // The counter wraps: 400_000 µJ to the top, plus 600_000 after = 1 J.
        zone(root.path(), "intel-rapl:0", 600_000, None);
        let MeterValue::Watts(w) = meter.read().await.unwrap() else {
            panic!("watts expected");
        };
        // 1 J over at least 100 ms: above 0, at most 10 W.
        assert!(w > 0.0 && w <= 10.0, "{w}");
    }
}
