//! Runs Samba's tools: separate arguments, no shell, English messages, a time
//! limit, and the child killed if the call is dropped.

use std::ffi::OsStr;
use std::process::Stdio;
use std::time::Duration;

use lar_domain::DomainError;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

/// What a finished tool left behind.
#[derive(Debug)]
pub(super) struct Finished {
    /// `None` when a signal ended it.
    pub code: Option<i32>,
    pub stderr: String,
}

impl Finished {
    pub(super) fn success(&self) -> bool {
        self.code == Some(0)
    }
}

/// Runs `program` with `args`, writing `stdin` (if any) to its input and then
/// closing it. A missing program is `Unavailable`; past `limit` the child is
/// killed and the call fails. `stdin` may be a secret: it is never logged and
/// never part of an error.
pub(super) async fn run<I, S>(
    program: &'static str,
    args: I,
    stdin: Option<&[u8]>,
    limit: Duration,
) -> Result<Finished, DomainError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    run_at(program, program, args, stdin, limit).await
}

/// [`run`] for a program at a given location (or name on `PATH`); errors name it `label`.
pub(super) async fn run_at<P, I, S>(
    label: &'static str,
    path: P,
    args: I,
    stdin: Option<&[u8]>,
    limit: Duration,
) -> Result<Finished, DomainError>
where
    P: AsRef<OsStr>,
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let program = label;
    let mut child = Command::new(path)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => DomainError::Unavailable(program),
            _ => DomainError::external(program, e),
        })?;
    let input = child.stdin.take();
    let work = async move {
        if let (Some(mut pipe), Some(bytes)) = (input, stdin) {
            pipe.write_all(bytes).await?;
            pipe.shutdown().await?;
            // Dropping the pipe closes it, so the tool sees the end of its input.
        }
        child.wait_with_output().await
    };
    let output = tokio::time::timeout(limit, work)
        .await
        .map_err(|_| DomainError::external(program, format!("no answer after {}s", limit.as_secs())))?
        .map_err(|e| DomainError::external(program, e))?;
    Ok(Finished {
        code: output.status.code(),
        stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn missing_program_is_unavailable() {
        let e = run("lar-no-such-tool", ["x"], None, Duration::from_secs(1))
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::Unavailable("lar-no-such-tool")));
    }

    #[tokio::test]
    async fn feeds_stdin_then_closes_it() {
        // grep only finishes once its input is closed, and succeeds only if it saw the line.
        let out = run(
            "grep",
            ["-qx", "two"],
            Some(b"one\ntwo\n"),
            Duration::from_secs(5),
        )
        .await
        .unwrap();
        assert!(out.success());
        let out = run(
            "grep",
            ["-qx", "three"],
            Some(b"one\ntwo\n"),
            Duration::from_secs(5),
        )
        .await
        .unwrap();
        assert!(!out.success());
    }

    #[tokio::test]
    async fn slow_program_is_killed_at_the_limit() {
        let started = std::time::Instant::now();
        let e = run("sleep", ["5"], None, Duration::from_millis(100))
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::External { .. }));
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}
