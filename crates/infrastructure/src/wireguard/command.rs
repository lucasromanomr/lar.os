//! Runs `wg`, `systemctl` and `apt-get`: separate arguments, no shell, a time limit.

use std::ffi::OsStr;
use std::process::Stdio;
use std::time::Duration;

use lar_domain::DomainError;
use tokio::process::Command;

/// What a finished program printed and whether it exited with 0.
#[derive(Debug)]
pub(super) struct Ran {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Runs `program` with `args` and returns its output whatever the exit code.
/// A missing program is `Unavailable(label)`; past `limit` the child is killed.
pub(super) async fn output<P, I, S>(
    label: &'static str,
    program: P,
    args: I,
    limit: Duration,
) -> Result<Ran, DomainError>
where
    P: AsRef<OsStr>,
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let child = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .env("DEBIAN_FRONTEND", "noninteractive")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => DomainError::Unavailable(label),
            _ => DomainError::external(label, e),
        })?;
    let out = tokio::time::timeout(limit, child.wait_with_output())
        .await
        .map_err(|_| DomainError::external(label, format!("no answer after {}s", limit.as_secs())))?
        .map_err(|e| DomainError::external(label, e))?;
    Ok(Ran {
        ok: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).trim().to_owned(),
    })
}

/// Like [`output`], but a non-zero exit is an error carrying the tool's message.
pub(super) async fn run<P, I, S>(
    label: &'static str,
    program: P,
    args: I,
    limit: Duration,
) -> Result<String, DomainError>
where
    P: AsRef<OsStr>,
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let ran = output(label, program, args, limit).await?;
    if !ran.ok {
        return Err(DomainError::external(label, ran.stderr));
    }
    Ok(ran.stdout)
}
