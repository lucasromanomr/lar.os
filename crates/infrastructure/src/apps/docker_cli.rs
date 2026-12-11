//! Running the `docker` command line. Arguments are always passed one by one,
//! never through a shell, and the server's own environment is withheld.

use std::collections::VecDeque;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use lar_domain::DomainError;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

/// Environment `docker` may see. Everything else is withheld, so a compose
/// file cannot read the server's variables through `${...}`.
const KEPT_ENV: [&str; 6] = [
    "PATH",
    "HOME",
    "DOCKER_HOST",
    "DOCKER_CONFIG",
    "DOCKER_CONTEXT",
    "XDG_RUNTIME_DIR",
];

/// A `docker` command with a clean environment, no input, killed if dropped.
pub(super) fn command(docker: &Path) -> Command {
    let mut cmd = Command::new(docker);
    cmd.env_clear()
        .envs(
            KEPT_ENV
                .iter()
                .filter_map(|k| std::env::var_os(k).map(|v| (k, v))),
        )
        .stdin(Stdio::null())
        .kill_on_drop(true);
    cmd
}

/// Runs `cmd` to the end. `what` names the action in errors.
pub(super) async fn run(cmd: &mut Command, what: &'static str, timeout: Duration) -> Result<(), DomainError> {
    let output = match tokio::time::timeout(timeout, cmd.output()).await {
        Err(_) => return Err(DomainError::external(what, "took too long and was stopped")),
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(DomainError::Unavailable("docker"));
        }
        Ok(Err(e)) => return Err(DomainError::external(what, e)),
        Ok(Ok(output)) => output,
    };
    if output.status.success() {
        return Ok(());
    }
    Err(failure(what, &String::from_utf8_lossy(&output.stderr)))
}

/// Stderr lines kept for the error message of a failed run.
const KEPT_STDERR: usize = 50;

/// Runs `cmd` to the end, handing every line it prints to `on_line` as it
/// comes (`true` for standard error). `what` names the action in errors.
pub(super) async fn run_lines(
    cmd: &mut Command,
    what: &'static str,
    timeout: Duration,
    on_line: &(dyn Fn(String, bool) + Send + Sync),
) -> Result<(), DomainError> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = match cmd.spawn() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(DomainError::Unavailable("docker")),
        Err(e) => return Err(DomainError::external(what, e)),
        Ok(child) => child,
    };
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let work = async {
        let read_out = async {
            if let Some(out) = stdout {
                let mut lines = BufReader::new(out).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    on_line(line, false);
                }
            }
        };
        let read_err = async {
            let mut tail = VecDeque::with_capacity(KEPT_STDERR);
            if let Some(err) = stderr {
                let mut lines = BufReader::new(err).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if tail.len() == KEPT_STDERR {
                        tail.pop_front();
                    }
                    tail.push_back(line.clone());
                    on_line(line, true);
                }
            }
            tail
        };
        let ((), tail) = tokio::join!(read_out, read_err);
        (child.wait().await, tail)
    };
    // On timeout the child is dropped, and `kill_on_drop` stops it.
    match tokio::time::timeout(timeout, work).await {
        Err(_) => Err(DomainError::external(what, "took too long and was stopped")),
        Ok((Err(e), _)) => Err(DomainError::external(what, e)),
        Ok((Ok(status), _)) if status.success() => Ok(()),
        Ok((Ok(_), tail)) => Err(failure(what, &Vec::from(tail).join("\n"))),
    }
}

/// Reads what `docker` printed when it failed. Only the last lines are kept:
/// Compose prints progress first and the reason last.
fn failure(what: &'static str, stderr: &str) -> DomainError {
    if stderr.contains("Cannot connect to the Docker daemon")
        || stderr.contains("Is the docker daemon running")
    {
        return DomainError::Unavailable("docker");
    }
    if stderr.contains("'compose' is not a docker command")
        || stderr.contains("unknown command: docker compose")
    {
        return DomainError::Unavailable("docker compose");
    }
    let lines: Vec<&str> = stderr.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    // Progress lines ("Container x  Healthy") say nothing about the failure;
    // when the reason is among the last lines, keep only that.
    let last = &lines[lines.len().saturating_sub(KEPT_REASON)..];
    let reasons: Vec<&str> = last.iter().copied().filter(|l| !is_progress(l)).collect();
    let kept = if reasons.is_empty() {
        last.to_vec()
    } else {
        reasons
    };
    DomainError::external(what, kept.join("; "))
}

/// Last stderr lines searched for the reason of a failure.
const KEPT_REASON: usize = 20;

/// Whether `line` is one of Compose's progress lines: a resource kind, its
/// name and a one-word state such as `Created`, `Started` or `Healthy`.
fn is_progress(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    matches!(words.as_slice(), [kind, _, state]
        if ["Container", "Network", "Volume", "Image"].contains(kind)
            && state.chars().all(|c| c.is_ascii_alphabetic()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_failures() {
        assert!(matches!(
            failure(
                "x",
                "Cannot connect to the Docker daemon at unix:///var/run/docker.sock"
            ),
            DomainError::Unavailable("docker")
        ));
        let many: String = (1..=9).map(|n| format!("line {n}\n")).collect();
        match failure("docker compose", &many) {
            DomainError::External { reason, .. } => {
                assert_eq!(
                    reason,
                    "line 1; line 2; line 3; line 4; line 5; line 6; line 7; line 8; line 9"
                )
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn keeps_the_reason_and_drops_progress() {
        let out = " Container a-redis-1 Started \n Container a-redis-1 Waiting \n Container a-redis-1 Healthy \n\
                   Container a-api-1 Error dependency api failed to start\n\
                   dependency failed to start: container a-api-1 is unhealthy\n Container a-redis-1 Healthy \n";
        match failure("docker compose", out) {
            DomainError::External { reason, .. } => assert_eq!(
                reason,
                "Container a-api-1 Error dependency api failed to start; dependency failed to start: container a-api-1 is unhealthy"
            ),
            other => panic!("{other:?}"),
        }
        let only_progress = " Container a-redis-1 Healthy \n";
        match failure("docker compose", only_progress) {
            DomainError::External { reason, .. } => assert_eq!(reason, "Container a-redis-1 Healthy"),
            other => panic!("{other:?}"),
        }
    }
}
