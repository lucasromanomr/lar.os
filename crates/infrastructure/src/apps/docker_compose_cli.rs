use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{ComposeLine, ComposeProject, ComposeRunner};

use super::docker_cli;

/// How long `up` waits for containers to run and pass their health checks.
const WAIT_SECONDS: u64 = 300;
/// Hard limit for one Compose call, above the wait.
const TIMEOUT: Duration = Duration::from_secs(WAIT_SECONDS + 120);

/// `docker compose` as a process. Images are pulled beforehand by the LarOS, so
/// `up` never pulls; it waits until the app is running (and healthy).
#[derive(Debug, Clone)]
pub struct DockerComposeCli {
    docker: PathBuf,
}

impl Default for DockerComposeCli {
    fn default() -> Self {
        Self::with_binary("docker")
    }
}

impl DockerComposeCli {
    /// Uses another `docker` binary (tests use a script that records its arguments).
    pub fn with_binary(docker: impl Into<PathBuf>) -> Self {
        Self {
            docker: docker.into(),
        }
    }

    /// `docker compose` for `project` (and `file`), with `args` after them.
    fn command(
        &self,
        project: &ComposeProject,
        file: Option<&Path>,
        args: &[&str],
    ) -> tokio::process::Command {
        let mut all: Vec<OsString> = vec!["compose".into(), "--project-name".into(), project.as_str().into()];
        if let Some(file) = file {
            all.extend(["--file".into(), file.into()]);
        }
        all.extend(args.iter().map(OsString::from));
        let mut cmd = docker_cli::command(&self.docker);
        cmd.args(&all);
        if let Some(dir) = file.and_then(Path::parent) {
            cmd.current_dir(dir);
        }
        cmd
    }

    async fn compose(
        &self,
        project: &ComposeProject,
        file: Option<&Path>,
        args: &[&str],
    ) -> Result<(), DomainError> {
        docker_cli::run(&mut self.command(project, file, args), "docker compose", TIMEOUT).await
    }
}

#[async_trait]
impl ComposeRunner for DockerComposeCli {
    async fn up(
        &self,
        project: &ComposeProject,
        file: &Path,
        output: &(dyn Fn(ComposeLine) + Send + Sync),
    ) -> Result<(), DomainError> {
        let wait = WAIT_SECONDS.to_string();
        let args = [
            "up",
            "--detach",
            "--pull",
            "never",
            "--remove-orphans",
            "--wait",
            "--wait-timeout",
            &wait,
        ];
        let mut cmd = self.command(project, Some(file), &args);
        let on_line = |text: String, stderr: bool| output(ComposeLine { text, stderr });
        docker_cli::run_lines(&mut cmd, "docker compose", TIMEOUT, &on_line).await
    }

    async fn down(
        &self,
        project: &ComposeProject,
        file: Option<&Path>,
        volumes: bool,
    ) -> Result<(), DomainError> {
        let mut args = vec!["down", "--remove-orphans"];
        if volumes {
            args.push("--volumes");
        }
        self.compose(project, file, &args).await
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use lar_domain::apps::AppId;

    use super::*;

    /// A `docker` that writes its arguments (and one server variable) to a file.
    fn fake_docker(dir: &Path, exit: u8) -> PathBuf {
        let script = dir.join("docker");
        let log = dir.join("args.txt");
        let body = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{log}'\necho \"PKG=$CARGO_PKG_NAME\" >> '{log}'\necho 'container web is unhealthy' >&2\nexit {exit}\n",
            log = log.display()
        );
        std::fs::write(&script, body).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        script
    }

    /// Runs `call` again while the kernel still sees the fresh script as open for
    /// writing (another test forked while it was being written: ETXTBSY).
    async fn settled<F: Future<Output = Result<(), DomainError>>>(
        call: impl Fn() -> F,
    ) -> Result<(), DomainError> {
        for _ in 0..20 {
            match call().await {
                Err(DomainError::External { reason, .. }) if reason.contains("Text file busy") => {
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                }
                other => return other,
            }
        }
        call().await
    }

    fn project() -> ComposeProject {
        AppId::parse("web").unwrap().project()
    }

    #[tokio::test]
    async fn passes_arguments_one_by_one_without_the_server_env() {
        let dir = tempfile::tempdir().unwrap();
        let cli = DockerComposeCli::with_binary(fake_docker(dir.path(), 0));
        let file = dir.path().join("my app; rm -rf x.yml");
        let p = project();
        let seen = std::sync::Mutex::new(Vec::new());
        let output = |line: ComposeLine| seen.lock().unwrap().push(line);
        settled(|| cli.up(&p, &file, &output)).await.unwrap();
        assert_eq!(
            seen.lock().unwrap().last(),
            Some(&ComposeLine {
                text: "container web is unhealthy".into(),
                stderr: true
            })
        );
        let args = std::fs::read_to_string(dir.path().join("args.txt")).unwrap();
        let expected = format!(
            "compose\n--project-name\nlar-web\n--file\n{}\nup\n--detach\n--pull\nnever\n--remove-orphans\n--wait\n--wait-timeout\n300\nPKG=\n",
            file.display()
        );
        assert_eq!(args, expected);

        settled(|| cli.down(&p, None, true)).await.unwrap();
        let args = std::fs::read_to_string(dir.path().join("args.txt")).unwrap();
        assert_eq!(
            args,
            "compose\n--project-name\nlar-web\ndown\n--remove-orphans\n--volumes\nPKG=\n"
        );
    }

    #[tokio::test]
    async fn failures_carry_compose_output() {
        let dir = tempfile::tempdir().unwrap();
        let cli = DockerComposeCli::with_binary(fake_docker(dir.path(), 1));
        let p = project();
        let err = settled(|| cli.down(&p, None, false)).await.unwrap_err();
        assert!(
            matches!(&err, DomainError::External { reason, .. } if reason == "container web is unhealthy"),
            "{err:?}"
        );
        let file = dir.path().join("app.yml");
        let err = settled(|| cli.up(&p, &file, &|_| ())).await.unwrap_err();
        assert!(
            matches!(&err, DomainError::External { reason, .. } if reason == "container web is unhealthy"),
            "{err:?}"
        );
        let missing = DockerComposeCli::with_binary(dir.path().join("nope"));
        assert!(matches!(
            missing.down(&project(), None, false).await,
            Err(DomainError::Unavailable("docker"))
        ));
        assert!(matches!(
            missing.up(&project(), &file, &|_| ()).await,
            Err(DomainError::Unavailable("docker"))
        ));
    }
}
