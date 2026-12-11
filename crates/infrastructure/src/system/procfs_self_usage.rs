//! The LarOS process's own CPU share and memory, from `/proc/self`.

use std::path::PathBuf;
use std::sync::Mutex;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::system::{SelfUsage, SelfUsageProbe};

use super::procfs_metrics::{bad, parse_cpu_times, percent};
use super::procfs_processes::{parse_stat, parse_status};

/// Reads `/proc/self/stat`, `/proc/self/status` and `/proc/stat`. The CPU share is this
/// process's jiffies over the machine's since the previous reading (no clock-tick constant needed).
#[derive(Debug)]
pub struct ProcfsSelfUsage {
    proc_root: PathBuf,
    /// Machine jiffies and own jiffies at the previous reading.
    previous: Mutex<Option<(u64, u64)>>,
}

impl Default for ProcfsSelfUsage {
    fn default() -> Self {
        Self::with_root("/proc")
    }
}

impl ProcfsSelfUsage {
    /// Points the probe at another /proc, for tests.
    pub fn with_root(proc_root: impl Into<PathBuf>) -> Self {
        Self {
            proc_root: proc_root.into(),
            previous: Mutex::new(None),
        }
    }

    async fn read(&self, file: &str, what: &'static str) -> Result<String, DomainError> {
        tokio::fs::read_to_string(self.proc_root.join(file))
            .await
            .map_err(|e| DomainError::Read {
                what,
                reason: e.to_string(),
            })
    }
}

#[async_trait]
impl SelfUsageProbe for ProcfsSelfUsage {
    async fn usage(&self) -> Result<SelfUsage, DomainError> {
        let machine = parse_cpu_times(&self.read("stat", "cpu").await?)
            .first()
            .map(|c| c.total)
            .ok_or_else(|| bad("cpu"))?;
        let (_, own, _) =
            parse_stat(&self.read("self/stat", "own process").await?).ok_or_else(|| bad("own process"))?;
        let (_, memory_bytes) = parse_status(&self.read("self/status", "own process").await?);
        let mut previous = self.previous.lock().map_err(|_| bad("own process"))?;
        let cpu_percent = previous.map_or(0.0, |(m, o)| {
            percent(own.saturating_sub(o), machine.saturating_sub(m))
        });
        *previous = Some((machine, own));
        Ok(SelfUsage {
            cpu_percent,
            memory_bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn write(root: &Path, machine: u64, own: u64) {
        std::fs::create_dir_all(root.join("self")).unwrap();
        std::fs::write(root.join("stat"), format!("cpu  {machine} 0 0 0 0 0 0 0 0 0\n")).unwrap();
        std::fs::write(
            root.join("self/stat"),
            format!("42 (lar server) S 1 1 1 0 -1 0 0 0 0 0 {own} 0 0 0 20 0 8 0 500 0 0\n"),
        )
        .unwrap();
        std::fs::write(
            root.join("self/status"),
            "Name:\tlar\nUid:\t0\t0\t0\t0\nVmRSS:\t   30000 kB\n",
        )
        .unwrap();
    }

    #[tokio::test]
    async fn reports_its_share_of_the_machine_since_last_time() {
        let dir = tempfile::tempdir().unwrap();
        let probe = ProcfsSelfUsage::with_root(dir.path());
        write(dir.path(), 1000, 10);
        let first = probe.usage().await.unwrap();
        assert!(first.cpu_percent.abs() < f32::EPSILON);
        assert_eq!(first.memory_bytes, 30_000 * 1024);
        write(dir.path(), 2000, 60);
        assert!((probe.usage().await.unwrap().cpu_percent - 5.0).abs() < 0.01);
    }
}
