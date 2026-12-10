//! Runs the `tailscale` client and helpers: separate arguments, no shell, a time limit.

use std::ffi::OsStr;
use std::process::{Output, Stdio};
use std::time::Duration;

use lar_domain::DomainError;
use tokio::process::Command;

/// Runs `program` with `args` and returns its output whatever the exit code.
/// A missing program is `Unavailable(label)`; past `limit` the child is killed.
pub(super) async fn output<P, I, S>(
    label: &'static str,
    program: P,
    args: I,
    limit: Duration,
) -> Result<Output, DomainError>
where
    P: AsRef<OsStr>,
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let child = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => DomainError::Unavailable(label),
            _ => DomainError::external(label, e),
        })?;
    tokio::time::timeout(limit, child.wait_with_output())
        .await
        .map_err(|_| DomainError::external(label, format!("no answer after {}s", limit.as_secs())))?
        .map_err(|e| DomainError::external(label, e))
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
    let out = output(label, program, args, limit).await?;
    if !out.status.success() {
        return Err(DomainError::external(
            label,
            format!(
                "exited with {}: {}",
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn missing_program_and_failure() {
        let e = run("tool", "lar-no-such-tool", ["x"], Duration::from_secs(1))
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::Unavailable("tool")));
        let e = run("false", "false", [""; 0], Duration::from_secs(5))
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::External { .. }));
        let out = output("false", "false", [""; 0], Duration::from_secs(5))
            .await
            .unwrap();
        assert!(!out.status.success());
    }
}
