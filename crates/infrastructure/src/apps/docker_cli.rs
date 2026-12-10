//! Running the `docker` command line. Arguments are always passed one by one,
//! never through a shell, and the server's own environment is withheld.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use lar_domain::DomainError;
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
    let tail = lines[lines.len().saturating_sub(5)..].join("\n");
    DomainError::external(what, tail)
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
                assert_eq!(reason, "line 5\nline 6\nline 7\nline 8\nline 9")
            }
            other => panic!("{other:?}"),
        }
    }
}
