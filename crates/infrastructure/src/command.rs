//! Runs the outside tools the adapters need: separate arguments, no shell, a time limit.

use std::ffi::OsStr;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use lar_domain::DomainError;
use tokio::process::Command;

/// What a finished program printed and whether it exited with 0.
#[derive(Debug)]
pub(crate) struct Ran {
    pub ok: bool,
    /// Exit code or signal, for messages.
    status: ExitStatus,
    pub stdout: String,
    pub stderr: String,
}

/// Runs `program` with `args` and returns its output whatever the exit code.
/// A missing program is `Unavailable(label)`; past `limit` the child is killed.
pub(crate) async fn output<P, I, S>(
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
        // Output in English and plain ASCII numbers whatever the machine's locale.
        .env("LC_ALL", "C")
        // Only `apt-get` reads it: never stop at a question nobody can answer.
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
        status: out.status,
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).trim().to_owned(),
    })
}

/// Like [`output`], but a non-zero exit is an error carrying the tool's message.
pub(crate) async fn run<P, I, S>(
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
        return Err(DomainError::external(
            label,
            format!("exited with {}: {}", ran.status, ran.stderr),
        ));
    }
    Ok(ran.stdout)
}

#[cfg(test)]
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
        assert!(e.to_string().contains("exited with"), "{e}");
        let ran = output("false", "false", [""; 0], Duration::from_secs(5))
            .await
            .unwrap();
        assert!(!ran.ok);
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
