//! Running the `docker` command line, shared by the engine and Compose adapters.
//! Arguments are always passed one by one, never through a shell.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use lar_domain::DomainError;
use tokio::process::Command;

/// Environment `docker` may see. Everything else is withheld, so a store
/// compose file cannot read Lar's own variables through `${...}`.
const KEPT_ENV: [&str; 6] = [
    "PATH",
    "HOME",
    "DOCKER_HOST",
    "DOCKER_CONFIG",
    "DOCKER_CONTEXT",
    "XDG_RUNTIME_DIR",
];

/// A `docker` command with a clean environment, no input, killed if dropped.
pub fn command(docker: &Path) -> Command {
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

/// Runs `cmd` to the end and returns what it printed. `what` names the action in errors.
pub async fn output(cmd: &mut Command, what: &'static str, timeout: Duration) -> Result<String, DomainError> {
    let output = match tokio::time::timeout(timeout, cmd.output()).await {
        Err(_) => return Err(DomainError::external(what, "took too long and was stopped")),
        Ok(Err(e)) => return Err(spawn_error(what, e)),
        Ok(Ok(output)) => output,
    };
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(failure(what, &String::from_utf8_lossy(&output.stderr)))
    }
}

/// `docker` could not even start.
pub fn spawn_error(what: &'static str, e: std::io::Error) -> DomainError {
    if e.kind() == std::io::ErrorKind::NotFound {
        DomainError::Unavailable("Docker")
    } else {
        DomainError::external(what, e)
    }
}

/// Reads what `docker` printed when it failed.
pub fn failure(what: &'static str, stderr: &str) -> DomainError {
    let stderr = stderr.trim();
    if stderr.contains("No such container") || stderr.contains("No such object") {
        DomainError::NotFound("container".into())
    } else if stderr.contains("Cannot connect to the Docker daemon")
        || stderr.contains("Is the docker daemon running")
        || stderr.contains("permission denied while trying to connect")
    {
        DomainError::Unavailable("Docker")
    } else if stderr.contains("'compose' is not a docker command")
        || stderr.contains("unknown command: docker compose")
    {
        DomainError::Unavailable("Docker Compose")
    } else {
        DomainError::external(what, stderr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_failures() {
        let not_found = failure("docker", "Error response from daemon: No such container: x");
        assert!(matches!(not_found, DomainError::NotFound(_)));
        let daemon = failure(
            "docker",
            "Cannot connect to the Docker daemon at unix:///var/run/docker.sock.",
        );
        assert!(matches!(daemon, DomainError::Unavailable("Docker")));
        let compose = failure("docker compose", "docker: 'compose' is not a docker command.");
        assert!(matches!(compose, DomainError::Unavailable("Docker Compose")));
        let other = failure("docker compose", "  pull access denied\n");
        assert!(matches!(other, DomainError::External { reason, .. } if reason == "pull access denied"));
    }

    #[tokio::test]
    async fn missing_binary_is_unavailable() {
        let err = output(
            &mut command(Path::new("/nonexistent/docker")),
            "docker",
            Duration::from_secs(5),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, DomainError::Unavailable("Docker")));
    }
}
