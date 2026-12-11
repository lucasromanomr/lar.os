//! Whether the server is busy, from `/proc`: the load average against the processor count, and
//! whether an `ffmpeg` is running (LarOS converting a video, or a media app like Jellyfin
//! transcoding one), so background work never competes with someone watching.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lar_domain::files::BusyProbe;

/// Busy above this share of the processors in the 1-minute load average.
const LOAD_SHARE: f64 = 0.7;

/// Reads `/proc` (or a fake one in tests).
#[derive(Debug, Clone)]
pub struct ProcBusyProbe {
    proc_root: PathBuf,
    cpus: f64,
}

impl ProcBusyProbe {
    pub fn new(proc_root: impl Into<PathBuf>) -> Self {
        let cpus = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        Self {
            proc_root: proc_root.into(),
            cpus: f64::from(u32::try_from(cpus).unwrap_or(1)),
        }
    }
}

/// The 1-minute load from `/proc/loadavg` ("0.52 0.58 0.59 1/389 12345").
fn load_of(raw: &str) -> Option<f64> {
    raw.split_whitespace().next()?.parse().ok()
}

/// Whether any process in `proc_root` is named `ffmpeg`.
fn ffmpeg_running(proc_root: &Path) -> bool {
    let Ok(dir) = std::fs::read_dir(proc_root) else {
        return false;
    };
    dir.flatten()
        .filter(|e| {
            e.file_name()
                .to_str()
                .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
        })
        .any(|e| std::fs::read_to_string(e.path().join("comm")).is_ok_and(|c| c.trim() == "ffmpeg"))
}

#[async_trait]
impl BusyProbe for ProcBusyProbe {
    async fn busy(&self) -> bool {
        let root = self.proc_root.clone();
        let limit = self.cpus * LOAD_SHARE;
        tokio::task::spawn_blocking(move || {
            let load = std::fs::read_to_string(root.join("loadavg"))
                .ok()
                .as_deref()
                .and_then(load_of);
            load.is_some_and(|l| l > limit) || ffmpeg_running(&root)
        })
        .await
        .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[tokio::test]
    async fn busy_on_high_load_or_a_running_ffmpeg() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("loadavg"), "0.10 0.2 0.3 1/2 3\n").unwrap();
        fs::create_dir(tmp.path().join("42")).unwrap();
        fs::write(tmp.path().join("42/comm"), "bash\n").unwrap();
        let probe = ProcBusyProbe {
            proc_root: tmp.path().into(),
            cpus: 4.0,
        };
        assert!(!probe.busy().await);
        fs::write(tmp.path().join("42/comm"), "ffmpeg\n").unwrap();
        assert!(probe.busy().await);
        fs::write(tmp.path().join("42/comm"), "bash\n").unwrap();
        fs::write(tmp.path().join("loadavg"), "3.5 0.2 0.3 1/2 3\n").unwrap();
        assert!(probe.busy().await);
    }
}
