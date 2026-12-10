use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::settings::{SystemTimezone, Timezone};
use tokio::io::AsyncReadExt;
use tokio::process::Command;

/// How long `timedatectl` may take before we give up on it.
const APPLY_TIMEOUT: Duration = Duration::from_secs(10);

/// The machine's time zone: known zones are the TZif files under the zoneinfo
/// folder; changes go through `timedatectl set-timezone`.
#[derive(Debug, Clone)]
pub struct HostTimezone {
    zoneinfo: PathBuf,
    timedatectl: PathBuf,
}

impl HostTimezone {
    /// Points at another zoneinfo folder and `timedatectl` program, for tests.
    pub fn new(zoneinfo: impl Into<PathBuf>, timedatectl: impl Into<PathBuf>) -> Self {
        Self {
            zoneinfo: zoneinfo.into(),
            timedatectl: timedatectl.into(),
        }
    }

    pub fn system() -> Self {
        Self::new("/usr/share/zoneinfo", "timedatectl")
    }
}

#[async_trait]
impl SystemTimezone for HostTimezone {
    async fn exists(&self, zone: &Timezone) -> Result<bool, DomainError> {
        // UTC is always valid, even on a system without the zone database.
        if zone.as_str() == "UTC" {
            return Ok(true);
        }
        // `Timezone` only allows plain segments (no `..`, no leading `/`), so this stays inside `zoneinfo`.
        let path = self.zoneinfo.join(zone.as_str());
        let mut file = match tokio::fs::File::open(&path).await {
            Ok(file) => file,
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::IsADirectory
                ) =>
            {
                return if tokio::fs::try_exists(&self.zoneinfo).await.unwrap_or(false) {
                    Ok(false)
                } else {
                    Err(DomainError::Unavailable("time zone database"))
                };
            }
            Err(e) => return Err(read_error(e)),
        };
        // Real zones are TZif files; this refuses other data files kept in the same folder.
        let mut magic = [0u8; 4];
        match file.read_exact(&mut magic).await {
            Ok(_) => Ok(&magic == b"TZif"),
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(false),
            Err(e) if e.kind() == std::io::ErrorKind::IsADirectory => Ok(false),
            Err(e) => Err(read_error(e)),
        }
    }

    async fn apply(&self, zone: &Timezone) -> Result<(), DomainError> {
        let output = Command::new(&self.timedatectl)
            .arg("set-timezone")
            .arg(zone.as_str())
            .kill_on_drop(true)
            .output();
        let output = match tokio::time::timeout(APPLY_TIMEOUT, output).await {
            Err(_) => return Err(DomainError::external("timedatectl", "timed out")),
            Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(DomainError::Unavailable("timedatectl"));
            }
            Ok(Err(e)) => return Err(DomainError::external("timedatectl", e)),
            Ok(Ok(output)) => output,
        };
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(DomainError::external(
                "timedatectl",
                format!("{}: {}", output.status, stderr.trim()),
            ));
        }
        Ok(())
    }
}

fn read_error(e: std::io::Error) -> DomainError {
    DomainError::Read {
        what: "time zone database",
        reason: e.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(name: &str) -> Timezone {
        Timezone::parse(name).unwrap()
    }

    fn zoneinfo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("America")).unwrap();
        std::fs::write(dir.path().join("America/Sao_Paulo"), b"TZif2\0\0\0").unwrap();
        std::fs::write(dir.path().join("posixrules"), b"not a zone").unwrap();
        std::fs::write(dir.path().join("empty"), b"").unwrap();
        dir
    }

    #[tokio::test]
    async fn knows_tzif_files_only() {
        let dir = zoneinfo();
        let tz = HostTimezone::new(dir.path(), "timedatectl");
        assert!(tz.exists(&zone("America/Sao_Paulo")).await.unwrap());
        assert!(tz.exists(&zone("UTC")).await.unwrap());
        for unknown in ["America/Nowhere", "America", "posixrules", "empty", "Mars/Base"] {
            assert!(!tz.exists(&zone(unknown)).await.unwrap(), "{unknown}");
        }
    }

    #[tokio::test]
    async fn missing_database_is_unavailable_but_utc_still_works() {
        let tz = HostTimezone::new("/nonexistent/zoneinfo", "timedatectl");
        assert!(tz.exists(&zone("UTC")).await.unwrap());
        let err = tz.exists(&zone("Europe/Lisbon")).await.unwrap_err();
        assert!(matches!(err, DomainError::Unavailable(_)), "{err:?}");
    }

    #[tokio::test]
    async fn apply_reports_how_the_program_went() {
        let dir = zoneinfo();
        let ok = HostTimezone::new(dir.path(), "true");
        ok.apply(&zone("America/Sao_Paulo")).await.unwrap();

        let failing = HostTimezone::new(dir.path(), "false");
        let err = failing.apply(&zone("America/Sao_Paulo")).await.unwrap_err();
        assert!(matches!(err, DomainError::External { .. }), "{err:?}");

        let missing = HostTimezone::new(dir.path(), "/nonexistent/timedatectl");
        let err = missing.apply(&zone("America/Sao_Paulo")).await.unwrap_err();
        assert!(matches!(err, DomainError::Unavailable("timedatectl")), "{err:?}");
    }
}
