//! Adapter: starts a package's `install.sh --upgrade` as its own systemd unit.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::updates::{InstallProgress, UpdateError, UpdateInstaller};

use super::file_install_journal::stamp;
use tokio::process::Command;

/// How long `systemd-run` may take to hand the unit over.
const START_LIMIT: Duration = Duration::from_secs(30);

/// Runs the installer through `systemd-run`, outside `lar.service`, so the
/// restart it does cannot kill it half-way.
#[derive(Debug, Clone)]
pub struct SystemdInstaller {
    /// Where an installed LarOS lives; a binary elsewhere is a development run.
    prefix: PathBuf,
    systemd_run: PathBuf,
}

impl SystemdInstaller {
    /// Other paths, for tests.
    pub fn new(prefix: impl Into<PathBuf>, systemd_run: impl Into<PathBuf>) -> Self {
        Self {
            prefix: prefix.into(),
            systemd_run: systemd_run.into(),
        }
    }

    /// The real machine: `/opt/lar` and `systemd-run` from `PATH`.
    pub fn system() -> Self {
        Self::new("/opt/lar", "systemd-run")
    }

    /// `systemd-run`'s arguments for the package unpacked in `dir`.
    fn args(dir: &Path, progress: &InstallProgress) -> Result<Vec<OsString>, DomainError> {
        let mut journal = OsString::from("--setenv=LAR_UPDATE_PROGRESS_DIR=");
        journal.push(
            dir.parent()
                .ok_or_else(|| UpdateError::install_failed("missing updates directory"))?,
        );
        let from = progress
            .from
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_default();
        let to = progress.to.as_ref().map(ToString::to_string).unwrap_or_default();
        Ok(vec![
            "--unit=lar-update".into(),
            "--collect".into(),
            "--quiet".into(),
            "--property=Type=exec".into(),
            journal,
            format!("--setenv=LAR_UPDATE_STARTED_AT={}", stamp(progress.started_at)?).into(),
            format!("--setenv=LAR_UPDATE_FROM={from}").into(),
            format!("--setenv=LAR_UPDATE_TO={to}").into(),
            dir.join("install.sh").into_os_string(),
            "--upgrade".into(),
        ])
    }
}

/// `program` as given when it has a folder, else the first match on `PATH`.
fn find_program(program: &Path) -> Option<PathBuf> {
    if program.components().count() > 1 {
        return program.is_file().then(|| program.to_owned());
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(program))
        .find(|p| p.is_file())
}

#[async_trait]
impl UpdateInstaller for SystemdInstaller {
    async fn ensure_installable(&self) -> Result<(), DomainError> {
        let exe = std::env::current_exe().map_err(UpdateError::not_installable)?;
        if !exe.starts_with(&self.prefix) {
            return Err(UpdateError::not_installable(format!(
                "LarOS runs from {}, not {}",
                exe.display(),
                self.prefix.display()
            )));
        }
        if find_program(&self.systemd_run).is_none() {
            return Err(UpdateError::not_installable("systemd-run is not installed"));
        }
        Ok(())
    }

    async fn start(&self, dir: &Path, progress: &InstallProgress) -> Result<(), DomainError> {
        let dir = tokio::fs::canonicalize(dir)
            .await
            .map_err(UpdateError::install_failed)?;
        if dir.starts_with(&self.prefix) {
            return Err(UpdateError::install_failed(
                "the update directory must live outside the installation",
            ));
        }
        let run = Command::new(&self.systemd_run)
            .args(Self::args(&dir, progress)?)
            .kill_on_drop(true)
            .output();
        let out = tokio::time::timeout(START_LIMIT, run)
            .await
            .map_err(|_| UpdateError::install_failed("systemd-run did not answer"))?
            .map_err(UpdateError::install_failed)?;
        if !out.status.success() {
            let why = String::from_utf8_lossy(&out.stderr);
            return Err(UpdateError::install_failed(format!(
                "systemd-run failed: {}",
                why.trim()
            )));
        }
        tracing::info!(dir = %dir.display(), "LarOS installer started");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn progress() -> InstallProgress {
        InstallProgress {
            started_at: std::time::SystemTime::UNIX_EPOCH,
            updated_at: std::time::SystemTime::UNIX_EPOCH,
            step: lar_domain::updates::InstallStep::Launch,
            outcome: lar_domain::updates::InstallOutcome::Running,
            from: Some(lar_domain::updates::Version::parse("0.1.0").unwrap()),
            to: Some(lar_domain::updates::Version::parse("0.2.0").unwrap()),
            download_percent: 100,
            finished_at: None,
            rollback_from: None,
        }
    }

    #[test]
    fn passes_each_argument_on_its_own() {
        let args =
            SystemdInstaller::args(Path::new("/var/lib/lar/updates/lar-0.2.0-aarch64"), &progress()).unwrap();
        assert_eq!(
            args,
            [
                "--unit=lar-update",
                "--collect",
                "--quiet",
                "--property=Type=exec",
                "--setenv=LAR_UPDATE_PROGRESS_DIR=/var/lib/lar/updates",
                "--setenv=LAR_UPDATE_STARTED_AT=1970-01-01T00:00:00Z",
                "--setenv=LAR_UPDATE_FROM=0.1.0",
                "--setenv=LAR_UPDATE_TO=0.2.0",
                "/var/lib/lar/updates/lar-0.2.0-aarch64/install.sh",
                "--upgrade"
            ]
            .map(OsString::from)
        );
    }

    #[tokio::test]
    async fn a_development_run_is_not_installable() {
        let err = SystemdInstaller::new("/opt/lar", "echo")
            .ensure_installable()
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("update_not_installable"));
        let here = std::env::current_exe().unwrap();
        let prefix = here.parent().unwrap();
        SystemdInstaller::new(prefix, "echo")
            .ensure_installable()
            .await
            .unwrap();
        let err = SystemdInstaller::new(prefix, "lar-no-systemd-run")
            .ensure_installable()
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("update_not_installable"));
    }

    // Never the real systemd-run: `true` and `false` stand in.
    #[tokio::test]
    async fn reports_a_failed_start() {
        let dir = tempfile::tempdir().unwrap();
        SystemdInstaller::new("/opt/lar", "true")
            .start(dir.path(), &progress())
            .await
            .unwrap();
        let err = SystemdInstaller::new("/opt/lar", "false")
            .start(dir.path(), &progress())
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("update_install_failed"));
        let err = SystemdInstaller::new("/opt/lar", "lar-no-systemd-run")
            .start(dir.path(), &progress())
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("update_install_failed"));
    }
}
