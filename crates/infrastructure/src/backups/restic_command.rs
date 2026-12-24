//! Runs restic: separate arguments, no shell, a clean environment, and the
//! password only in restic's password environment variables.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use lar_domain::DomainError;
use tokio::process::Command;

/// How long removing stale locks may take.
const UNLOCK_LIMIT: Duration = Duration::from_secs(300);

/// Use the same executable lookup for the availability probe and the work it enables.
pub(super) fn system_command(program: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .env_clear()
        .env(
            "PATH",
            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
        )
        .env("HOME", "/root")
        .env("LC_ALL", "C")
        .kill_on_drop(true);
    command
}

/// What a finished restic printed.
#[derive(Debug)]
pub(super) struct Output {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Output {
    pub fn ok(&self) -> bool {
        self.code == Some(0)
    }

    /// restic 0.17 exits 12 on a wrong password; older ones say it on stderr.
    pub fn wrong_password(&self) -> bool {
        self.code == Some(12) || self.stderr.contains("wrong password")
    }

    /// restic 0.17 exits 11 when another process holds the repository; older ones say it on stderr.
    fn locked(&self) -> bool {
        self.code == Some(11) || self.stderr.contains("repository is already locked")
    }

    /// A failure as an error carrying restic's last message.
    pub fn error(&self) -> DomainError {
        if self.wrong_password() {
            return wrong_password();
        }
        let last = self
            .stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("failed");
        DomainError::external("restic", last.trim())
    }
}

pub(super) fn wrong_password() -> DomainError {
    DomainError::invalid("backup_wrong_password", "the password does not open these copies")
}

/// One repository: where it is and the key that opens it.
pub(super) struct Restic<'a> {
    pub program: &'a Path,
    pub cache: &'a Path,
    pub repo: PathBuf,
    pub password: &'a str,
}

impl Restic<'_> {
    /// Runs `restic <args>`; `limit` kills it after that long (long copies and
    /// restores pass `None`).
    pub async fn run(&self, args: &[&str], limit: Option<Duration>) -> Result<Output, DomainError> {
        self.invoke(args, limit, None, None).await
    }

    /// Copy a single snapshot into this fresh repository with the same password.
    pub(super) async fn copy_from(
        &self,
        source: &Path,
        id: &lar_domain::backups::SnapshotId,
    ) -> Result<(), DomainError> {
        let out = self
            .invoke(&["copy", id.as_str()], None, Some(source), None)
            .await?;
        if out.ok() { Ok(()) } else { Err(out.error()) }
    }

    /// Build a process with the same private repository settings for streaming commands.
    pub(super) fn command(&self, args: &[&str]) -> Command {
        let mut command = system_command(self.program);
        command
            .args(args)
            .env("RESTIC_REPOSITORY", &self.repo)
            .env("RESTIC_PASSWORD", self.password)
            .env("RESTIC_CACHE_DIR", self.cache)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    /// Runs restic, clearing a lock left by a restic that was killed (a power cut, a restart).
    /// `unlock` removes only locks whose process is gone or that stopped being refreshed, so a
    /// repository really in use stays locked and the first failure stands.
    pub(super) async fn invoke(
        &self,
        args: &[&str],
        limit: Option<Duration>,
        source: Option<&Path>,
        rclone: Option<&Path>,
    ) -> Result<Output, DomainError> {
        let out = self.invoke_once(args, limit, source, rclone).await?;
        if !out.locked() {
            return Ok(out);
        }
        tracing::warn!("restic: the repository is locked; removing stale locks");
        if !self
            .invoke_once(&["unlock"], Some(UNLOCK_LIMIT), None, rclone)
            .await?
            .ok()
        {
            return Ok(out);
        }
        self.invoke_once(args, limit, source, rclone).await
    }

    async fn invoke_once(
        &self,
        args: &[&str],
        limit: Option<Duration>,
        source: Option<&Path>,
        rclone: Option<&Path>,
    ) -> Result<Output, DomainError> {
        let mut command = self.command(args);
        if let Some(config) = rclone {
            command
                .env("RCLONE_CONFIG", config)
                .args(["--no-cache", "--quiet"]);
        }
        if let Some(path) = source {
            command
                .env("RESTIC_FROM_REPOSITORY", path)
                .env("RESTIC_FROM_PASSWORD", self.password);
        }
        let child = command.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => DomainError::Unavailable("restic"),
            _ => DomainError::external("restic", e),
        })?;
        let wait = child.wait_with_output();
        let out = match limit {
            Some(limit) => tokio::time::timeout(limit, wait).await.map_err(|_| {
                DomainError::external("restic", format!("no answer after {}s", limit.as_secs()))
            })?,
            None => wait.await,
        }
        .map_err(|e| DomainError::external("restic", e))?;
        Ok(Output {
            code: out.status.code(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }

    /// Like [`Self::run`], but anything but exit 0 is an error.
    pub async fn ok(&self, args: &[&str], limit: Option<Duration>) -> Result<Output, DomainError> {
        let out = self.run(args, limit).await?;
        if out.ok() { Ok(out) } else { Err(out.error()) }
    }
}
