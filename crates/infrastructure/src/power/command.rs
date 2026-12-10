//! Runs the outside tools of this feature: separate arguments, no shell, a time limit.

use std::ffi::OsStr;
use std::process::Stdio;
use std::time::Duration;

use lar_domain::DomainError;
use tokio::process::Command;

/// Runs `program` with `args` and returns its standard output when it exits with 0.
/// `label` names the tool in errors. A missing program is `Unavailable`; past
/// `limit` the child is killed (`kill_on_drop`) and the call fails.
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
    let child = Command::new(program)
        .args(args)
        // Output in English and plain ASCII numbers whatever the machine's locale.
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
    let output = tokio::time::timeout(limit, child.wait_with_output())
        .await
        .map_err(|_| DomainError::external(label, format!("no answer after {}s", limit.as_secs())))?
        .map_err(|e| DomainError::external(label, e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(DomainError::external(
            label,
            format!("exited with {}: {}", output.status, stderr.trim()),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn missing_program_is_unavailable() {
        let e = run("tool", "lar-no-such-tool", ["x"], Duration::from_secs(1))
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::Unavailable("tool")));
    }

    #[tokio::test]
    async fn failure_and_timeout_are_errors() {
        let e = run("false", "false", [""; 0], Duration::from_secs(5))
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::External { .. }));
        let started = std::time::Instant::now();
        let e = run("sleep", "sleep", ["5"], Duration::from_millis(100))
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::External { .. }));
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test]
    async fn returns_stdout_with_arguments_kept_apart() {
        let out = run("echo", "echo", ["a b", "; reboot"], Duration::from_secs(5))
            .await
            .unwrap();
        assert_eq!(out, "a b ; reboot\n");
    }
}
