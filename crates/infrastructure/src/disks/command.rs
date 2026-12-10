//! Runs the outside tools of this feature: separate arguments, no shell, a time limit.

use std::ffi::OsStr;
use std::process::Stdio;
use std::time::Duration;

use lar_domain::DomainError;
use tokio::process::Command;

/// What a finished tool left behind.
#[derive(Debug)]
pub(super) struct Finished {
    /// `None` when a signal ended it.
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

/// Runs `program` with `args`. A missing program is `Unavailable`; past `limit`
/// the child is killed (dropping it with `kill_on_drop`) and the call fails.
pub(super) async fn run<I, S>(
    program: &'static str,
    args: I,
    limit: Duration,
) -> Result<Finished, DomainError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let child = Command::new(program)
        .args(args)
        // Tool messages in English, whatever the machine's locale; we match on some of them.
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => DomainError::Unavailable(program),
            _ => DomainError::external(program, e),
        })?;
    let output = tokio::time::timeout(limit, child.wait_with_output())
        .await
        .map_err(|_| DomainError::external(program, format!("no answer after {}s", limit.as_secs())))?
        .map_err(|e| DomainError::external(program, e))?;
    Ok(Finished {
        code: output.status.code(),
        stdout: output.stdout,
        stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn missing_program_is_unavailable() {
        let e = run("lar-no-such-tool", ["x"], Duration::from_secs(1))
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::Unavailable("lar-no-such-tool")));
    }

    #[tokio::test]
    async fn slow_program_is_killed_at_the_limit() {
        let started = std::time::Instant::now();
        let e = run("sleep", ["5"], Duration::from_millis(100)).await.unwrap_err();
        assert!(matches!(e, DomainError::External { .. }));
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test]
    async fn captures_code_and_output() {
        let out = run("ls", ["/lar-does-not-exist"], Duration::from_secs(5))
            .await
            .unwrap();
        assert_ne!(out.code, Some(0));
        assert!(!out.stderr.is_empty());
    }
}
