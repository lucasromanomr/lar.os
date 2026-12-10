use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::system::{LoadAverage, Memory, SystemProbe, SystemSummary};

/// Reads the machine summary from `/proc` and `/etc/hostname`.
#[derive(Debug, Clone)]
pub struct ProcfsSystemProbe {
    proc_root: PathBuf,
    hostname_file: PathBuf,
}

impl Default for ProcfsSystemProbe {
    fn default() -> Self {
        Self {
            proc_root: "/proc".into(),
            hostname_file: "/etc/hostname".into(),
        }
    }
}

impl ProcfsSystemProbe {
    /// Points the probe at another root, for tests or a container with the host's /proc mounted.
    pub fn with_roots(proc_root: impl Into<PathBuf>, hostname_file: impl Into<PathBuf>) -> Self {
        Self {
            proc_root: proc_root.into(),
            hostname_file: hostname_file.into(),
        }
    }

    async fn read(&self, what: &'static str, path: PathBuf) -> Result<String, DomainError> {
        tokio::fs::read_to_string(path)
            .await
            .map_err(|e| DomainError::Read {
                what,
                reason: e.to_string(),
            })
    }
}

#[async_trait]
impl SystemProbe for ProcfsSystemProbe {
    async fn summary(&self) -> Result<SystemSummary, DomainError> {
        let (hostname, uptime, loadavg, meminfo) = tokio::try_join!(
            self.read("hostname", self.hostname_file.clone()),
            self.read("uptime", self.proc_root.join("uptime")),
            self.read("load average", self.proc_root.join("loadavg")),
            self.read("memory", self.proc_root.join("meminfo")),
        )?;
        Ok(SystemSummary {
            hostname: hostname.trim().to_owned(),
            uptime: parse_uptime(&uptime)?,
            load: parse_loadavg(&loadavg)?,
            memory: parse_meminfo(&meminfo)?,
        })
    }
}

fn bad(what: &'static str) -> DomainError {
    DomainError::Read {
        what,
        reason: "unexpected format".into(),
    }
}

fn parse_uptime(raw: &str) -> Result<Duration, DomainError> {
    raw.split_whitespace()
        .next()
        .and_then(|s| s.parse::<f64>().ok())
        .map(Duration::from_secs_f64)
        .ok_or_else(|| bad("uptime"))
}

fn parse_loadavg(raw: &str) -> Result<LoadAverage, DomainError> {
    let mut it = raw.split_whitespace().map(str::parse::<f64>);
    match (it.next(), it.next(), it.next()) {
        (Some(Ok(one)), Some(Ok(five)), Some(Ok(fifteen))) => Ok(LoadAverage { one, five, fifteen }),
        _ => Err(bad("load average")),
    }
}

fn parse_meminfo(raw: &str) -> Result<Memory, DomainError> {
    let kib = |key: &str| {
        raw.lines()
            .find_map(|l| {
                l.strip_prefix(key)?
                    .trim()
                    .strip_suffix("kB")?
                    .trim()
                    .parse::<u64>()
                    .ok()
            })
            .map(|v| v * 1024)
    };
    match (kib("MemTotal:"), kib("MemAvailable:")) {
        (Some(total_bytes), Some(available_bytes)) => Ok(Memory {
            total_bytes,
            available_bytes,
        }),
        _ => Err(bad("memory")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_files() {
        assert_eq!(parse_uptime("12345.67 4000.00\n").unwrap().as_secs(), 12345);
        let load = parse_loadavg("0.52 0.58 0.59 1/389 12345\n").unwrap();
        assert_eq!(load.five, 0.58);
        let mem = parse_meminfo("MemTotal:        8000000 kB\nMemFree: 1 kB\nMemAvailable:    6000000 kB\n")
            .unwrap();
        assert_eq!(mem.total_bytes, 8_000_000 * 1024);
        assert_eq!(mem.available_bytes, 6_000_000 * 1024);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_uptime("").is_err());
        assert!(parse_loadavg("a b c").is_err());
        assert!(parse_meminfo("MemTotal: 1 kB\n").is_err());
    }

    #[tokio::test]
    async fn reads_a_fake_proc_tree() {
        let dir = std::env::temp_dir().join(format!("lar-proc-{}", std::process::id()));
        tokio::fs::create_dir_all(&dir).await.unwrap();
        tokio::fs::write(dir.join("uptime"), "10.0 1.0").await.unwrap();
        tokio::fs::write(dir.join("loadavg"), "1 2 3 1/1 1")
            .await
            .unwrap();
        tokio::fs::write(dir.join("meminfo"), "MemTotal: 4 kB\nMemAvailable: 1 kB\n")
            .await
            .unwrap();
        tokio::fs::write(dir.join("hostname"), "pi5\n").await.unwrap();

        let s = ProcfsSystemProbe::with_roots(&dir, dir.join("hostname"))
            .summary()
            .await
            .unwrap();
        assert_eq!(s.hostname, "pi5");
        assert_eq!(s.memory.used_bytes(), 3 * 1024);
        tokio::fs::remove_dir_all(&dir).await.unwrap();
    }
}
