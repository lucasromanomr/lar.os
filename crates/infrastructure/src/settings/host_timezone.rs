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
/// folder; changes go through `timedatectl set-timezone`; the current zone is
/// read from the `/etc/localtime` link, or `/etc/timezone` when that is a copy.
#[derive(Debug, Clone)]
pub struct HostTimezone {
    zoneinfo: PathBuf,
    timedatectl: PathBuf,
    etc: PathBuf,
}

impl HostTimezone {
    /// Points at another zoneinfo folder, `timedatectl` program and `/etc`, for tests.
    pub fn new(
        zoneinfo: impl Into<PathBuf>,
        timedatectl: impl Into<PathBuf>,
        etc: impl Into<PathBuf>,
    ) -> Self {
        Self {
            zoneinfo: zoneinfo.into(),
            timedatectl: timedatectl.into(),
            etc: etc.into(),
        }
    }

    /// The real machine.
    pub fn system() -> Self {
        Self::new("/usr/share/zoneinfo", "timedatectl", "/etc")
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

    async fn current(&self) -> Result<Option<Timezone>, DomainError> {
        if let Ok(target) = tokio::fs::read_link(self.etc.join("localtime")).await
            && let Some(zone) = zone_from_link(&target)
        {
            return Ok(Some(zone));
        }
        match tokio::fs::read_to_string(self.etc.join("timezone")).await {
            Ok(text) => Ok(Timezone::parse(text.trim()).ok()),
            // No link and no file: the machine runs on UTC or does not say.
            Err(_) => Ok(None),
        }
    }
}

/// The zone name inside a `/etc/localtime` link target such as
/// `../usr/share/zoneinfo/America/Sao_Paulo`.
fn zone_from_link(target: &std::path::Path) -> Option<Timezone> {
    let target = target.to_str()?;
    let (_, name) = target.rsplit_once("zoneinfo/")?;
    // Debian links some systems through `posix/` or `right/` copies of the database.
    let name = name
        .strip_prefix("posix/")
        .or_else(|| name.strip_prefix("right/"))
        .unwrap_or(name);
    Timezone::parse(name).ok()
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
        let tz = HostTimezone::new(dir.path(), "timedatectl", "/nonexistent");
        assert!(tz.exists(&zone("America/Sao_Paulo")).await.unwrap());
        assert!(tz.exists(&zone("UTC")).await.unwrap());
        for unknown in ["America/Nowhere", "America", "posixrules", "empty", "Mars/Base"] {
            assert!(!tz.exists(&zone(unknown)).await.unwrap(), "{unknown}");
        }
    }

    #[tokio::test]
    async fn missing_database_is_unavailable_but_utc_still_works() {
        let tz = HostTimezone::new("/nonexistent/zoneinfo", "timedatectl", "/nonexistent");
        assert!(tz.exists(&zone("UTC")).await.unwrap());
        let err = tz.exists(&zone("Europe/Lisbon")).await.unwrap_err();
        assert!(matches!(err, DomainError::Unavailable(_)), "{err:?}");
    }

    #[tokio::test]
    async fn apply_reports_how_the_program_went() {
        let dir = zoneinfo();
        let ok = HostTimezone::new(dir.path(), "true", "/nonexistent");
        ok.apply(&zone("America/Sao_Paulo")).await.unwrap();

        let failing = HostTimezone::new(dir.path(), "false", "/nonexistent");
        let err = failing.apply(&zone("America/Sao_Paulo")).await.unwrap_err();
        assert!(matches!(err, DomainError::External { .. }), "{err:?}");

        let missing = HostTimezone::new(dir.path(), "/nonexistent/timedatectl", "/nonexistent");
        let err = missing.apply(&zone("America/Sao_Paulo")).await.unwrap_err();
        assert!(matches!(err, DomainError::Unavailable("timedatectl")), "{err:?}");
    }

    #[tokio::test]
    async fn current_reads_the_localtime_link_then_the_timezone_file() {
        let etc = tempfile::tempdir().unwrap();
        let tz = HostTimezone::new("/nonexistent", "timedatectl", etc.path());
        assert_eq!(tz.current().await.unwrap(), None);

        std::fs::write(etc.path().join("timezone"), "Europe/Lisbon\n").unwrap();
        assert_eq!(tz.current().await.unwrap(), Some(zone("Europe/Lisbon")));

        std::os::unix::fs::symlink(
            "../usr/share/zoneinfo/America/Sao_Paulo",
            etc.path().join("localtime"),
        )
        .unwrap();
        assert_eq!(tz.current().await.unwrap(), Some(zone("America/Sao_Paulo")));
    }

    #[test]
    fn zone_from_link_skips_database_copies() {
        let link = |p: &str| zone_from_link(std::path::Path::new(p));
        assert_eq!(
            link("/usr/share/zoneinfo/posix/Asia/Tokyo"),
            Some(zone("Asia/Tokyo"))
        );
        assert_eq!(link("/usr/share/zoneinfo/UTC"), Some(zone("UTC")));
        assert_eq!(link("/somewhere/else"), None);
    }
}
