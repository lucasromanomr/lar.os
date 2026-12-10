use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{AppId, ComposeRunner};

use super::docker_cli;

/// Longest a single Compose command may run (a big pull on a slow link).
const TIMEOUT: Duration = Duration::from_secs(30 * 60);

/// Runs `docker compose --project-name lar-<id> --file <file>... <command>`.
#[derive(Debug, Clone)]
pub struct DockerComposeCli {
    docker: PathBuf,
}

impl Default for DockerComposeCli {
    fn default() -> Self {
        Self {
            docker: PathBuf::from("docker"),
        }
    }
}

impl DockerComposeCli {
    /// Uses another `docker` binary (tests point this at a stand-in script).
    pub fn with_binary(docker: impl Into<PathBuf>) -> Self {
        Self {
            docker: docker.into(),
        }
    }

    async fn run(&self, app: &AppId, files: &[PathBuf], command: &[&str]) -> Result<(), DomainError> {
        let mut args: Vec<OsString> = vec!["compose".into(), "--project-name".into(), app.project().into()];
        for file in files {
            args.push("--file".into());
            args.push(file.into());
        }
        args.extend(command.iter().map(OsString::from));
        let mut cmd = docker_cli::command(&self.docker);
        cmd.args(&args);
        if let Some(dir) = files.first().and_then(|f| f.parent()) {
            cmd.current_dir(dir);
        }
        docker_cli::output(&mut cmd, "docker compose", TIMEOUT)
            .await
            .map(drop)
    }
}

#[async_trait]
impl ComposeRunner for DockerComposeCli {
    async fn pull(&self, app: &AppId, files: &[PathBuf]) -> Result<(), DomainError> {
        self.run(app, files, &["pull", "--quiet"]).await
    }

    async fn up(&self, app: &AppId, files: &[PathBuf]) -> Result<(), DomainError> {
        self.run(app, files, &["up", "--detach", "--remove-orphans"])
            .await
    }

    async fn down(&self, app: &AppId, files: &[PathBuf], remove_volumes: bool) -> Result<(), DomainError> {
        let mut command = vec!["down", "--remove-orphans"];
        if remove_volumes {
            command.push("--volumes");
        }
        self.run(app, files, &command).await
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use super::*;

    /// A `docker` stand-in that writes its arguments and some env to a file,
    /// then fails when its first file argument is named `fail.yml`.
    fn fake_docker(dir: &Path) -> PathBuf {
        let script = dir.join("docker");
        let log = dir.join("args.txt");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\necho \"PKG=$CARGO_PKG_NAME\" >> '{}'\ncase \"$5\" in *fail.yml) echo 'pull access denied' >&2; exit 1;; esac\n",
                log.display(),
                log.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        script
    }

    #[tokio::test]
    async fn passes_arguments_one_by_one_and_hides_the_server_env() {
        let dir = tempfile::tempdir().unwrap();
        let cli = DockerComposeCli::with_binary(fake_docker(dir.path()));
        let app = AppId::parse("adminer").unwrap();
        let file = dir.path().join("my app; rm -rf x.yml");
        // `cargo test` sets CARGO_PKG_NAME for this process; Compose must not see it.
        assert!(std::env::var_os("CARGO_PKG_NAME").is_some());
        cli.down(&app, std::slice::from_ref(&file), true).await.unwrap();
        let args = std::fs::read_to_string(dir.path().join("args.txt")).unwrap();
        let expected = format!(
            "compose\n--project-name\nlar-adminer\n--file\n{}\ndown\n--remove-orphans\n--volumes\nPKG=\n",
            file.display()
        );
        assert_eq!(args, expected);
    }

    #[tokio::test]
    async fn failure_carries_compose_output() {
        let dir = tempfile::tempdir().unwrap();
        let cli = DockerComposeCli::with_binary(fake_docker(dir.path()));
        let app = AppId::parse("adminer").unwrap();
        let err = cli.pull(&app, &[dir.path().join("fail.yml")]).await.unwrap_err();
        assert!(
            matches!(&err, DomainError::External { reason, .. } if reason == "pull access denied"),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn missing_docker_is_unavailable() {
        let cli = DockerComposeCli::with_binary("/nonexistent/docker");
        let err = cli.up(&AppId::parse("x").unwrap(), &[]).await.unwrap_err();
        assert!(matches!(err, DomainError::Unavailable("Docker")));
    }
}
