//! Runs the outside tools of this feature: separate arguments, no shell, a time limit.

use std::ffi::OsStr;
use std::os::fd::OwnedFd;
use std::process::Stdio;
use std::time::Duration;

use command_fds::{CommandFdExt, FdMapping};
use lar_domain::DomainError;
use tokio::process::Command;

use super::pinned_dir::CHILD_FD;

/// What a finished tool left behind.
#[derive(Debug)]
pub(crate) struct Finished {
    /// `None` when a signal ended it.
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

/// Runs `program` with `args`. A missing program is `Unavailable`; past `limit`
/// the child is killed (dropping it with `kill_on_drop`) and the call fails.
pub(crate) async fn run<I, S>(
    program: &'static str,
    args: I,
    limit: Duration,
) -> Result<Finished, DomainError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    finish(program, Command::new(program).args(args), limit).await
}

/// Like [`run`], with `dir` open in the child as descriptor
/// [`CHILD_FD`] (`/proc/self/fd/3`), so a mount target never has to be named
/// by a path that could change before the program gets to it.
pub(crate) async fn run_pinned<I, S>(
    program: &'static str,
    args: I,
    limit: Duration,
    dir: &OwnedFd,
) -> Result<Finished, DomainError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mapping = FdMapping {
        parent_fd: dir.try_clone().map_err(|e| DomainError::external(program, e))?,
        child_fd: CHILD_FD,
    };
    let mut command = Command::new(program);
    command
        .args(args)
        .fd_mappings(vec![mapping])
        .map_err(|e| DomainError::external(program, e))?;
    finish(program, &mut command, limit).await
}

async fn finish(
    program: &'static str,
    command: &mut Command,
    limit: Duration,
) -> Result<Finished, DomainError> {
    let child = command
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

    #[tokio::test]
    async fn pinned_folder_is_open_in_the_child() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("marker"), "").unwrap();
        let dir = std::fs::File::open(tmp.path()).unwrap();
        let out = run_pinned(
            "ls",
            [super::super::pinned_dir::CHILD_TARGET],
            Duration::from_secs(5),
            &dir.into(),
        )
        .await
        .unwrap();
        assert_eq!(out.code, Some(0), "{}", out.stderr);
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "marker");
    }
}
