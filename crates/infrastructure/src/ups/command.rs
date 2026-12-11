//! Runs NUT's tools, `systemctl` and `apt-get`: separate arguments, no shell, a time limit.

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
}

/// Runs `program`; a missing program is `ups_nut_missing`, past `limit` the child is killed.
pub(super) async fn output<I, S>(program: &str, args: I, limit: Duration) -> Result<Ran, DomainError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let child = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .env("DEBIAN_FRONTEND", "noninteractive")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => {
                DomainError::unavailable_rule("ups_nut_missing", "NUT is not installed")
            }
            _ => DomainError::external("nut", e),
        })?;
    let out = tokio::time::timeout(limit, child.wait_with_output())
        .await
        .map_err(|_| {
            DomainError::external(
                "nut",
                format!("{program} gave no answer after {}s", limit.as_secs()),
            )
        })?
        .map_err(|e| DomainError::external("nut", e))?;
    Ok(Ran {
        ok: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
    })
}
