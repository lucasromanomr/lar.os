use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use super::docker_convert::{
    PROJECT_LABEL, SERVICE_LABEL, container_name, label, map_err, service_name, split_lines, to_container,
    to_stats,
};
use async_trait::async_trait;
use bollard::Docker;
use bollard::models::{ContainerSummary, ContainerSummaryStateEnum};
use bollard::query_parameters::{
    ListContainersOptionsBuilder, LogsOptionsBuilder, RestartContainerOptions, StartContainerOptions,
    StatsOptionsBuilder, StopContainerOptions,
};
use futures_util::{StreamExt, TryStreamExt, stream};
use lar_domain::DomainError;
use lar_domain::apps::{
    AppContainer, ComposeProject, ContainerAction, ContainerEngine, ContainerStats, ContainerUsage, LogLines,
    LogQuery,
};
use tokio::sync::Semaphore;

/// Image pulls at the same time for the whole server, so the Pi's disk and
/// network are not saturated by several installs at once.
const PULL_CONCURRENCY: usize = 2;
/// Stats calls run at the same time per request; each takes about a second
/// because Docker samples CPU twice.
const STATS_CONCURRENCY: usize = 4;

/// Docker through its Engine API (`DOCKER_HOST`, or the local socket).
///
/// The client connects lazily, so a server without Docker still starts; every
/// call then answers `Unavailable("docker")` and retries creating the client,
/// so Docker started after LarOS is picked up without a restart.
#[derive(Debug, Clone)]
pub struct BollardEngine {
    docker: Arc<OnceLock<Docker>>,
    pub(super) pulls: Arc<Semaphore>,
}

impl BollardEngine {
    pub fn connect() -> Self {
        let engine = Self {
            docker: Arc::new(OnceLock::new()),
            pulls: Arc::new(Semaphore::new(PULL_CONCURRENCY)),
        };
        if let Err(e) = engine.docker() {
            tracing::warn!(error = %e, "docker client not created; will retry on use");
        }
        engine
    }

    pub(crate) fn docker(&self) -> Result<&Docker, DomainError> {
        if let Some(docker) = self.docker.get() {
            return Ok(docker);
        }
        let docker = Docker::connect_with_defaults().map_err(map_err)?;
        // A concurrent caller may have won the race; either client works.
        Ok(self.docker.get_or_init(|| docker))
    }

    /// Containers of one Compose project, oldest first (Compose creates dependencies first).
    pub(super) async fn project_containers(
        &self,
        project: &ComposeProject,
    ) -> Result<Vec<ContainerSummary>, DomainError> {
        let filters = HashMap::from([("label", vec![format!("{PROJECT_LABEL}={project}")])]);
        let options = ListContainersOptionsBuilder::new()
            .all(true)
            .filters(&filters)
            .build();
        let mut list = self
            .docker()?
            .list_containers(Some(options))
            .await
            .map_err(map_err)?;
        list.sort_by_key(|c| c.created.unwrap_or_default());
        Ok(list)
    }
}

#[async_trait]
impl ContainerEngine for BollardEngine {
    async fn page_ready(&self, endpoint: &lar_domain::apps::SelectionEndpoint, wait: bool) -> bool {
        super::readiness::check(self, endpoint, wait).await
    }

    async fn list_containers(&self) -> Result<Vec<AppContainer>, DomainError> {
        let options = ListContainersOptionsBuilder::new().all(true).build();
        let list = self
            .docker()?
            .list_containers(Some(options))
            .await
            .map_err(map_err)?;
        Ok(list.into_iter().filter_map(to_container).collect())
    }

    async fn project_bind_sources(
        &self,
        project: &ComposeProject,
    ) -> Result<Vec<std::path::PathBuf>, DomainError> {
        self.project_containers(project)
            .await?
            .into_iter()
            .flat_map(|container| container.mounts.unwrap_or_default())
            .filter(|mount| mount.typ.as_deref() == Some("bind"))
            .map(|mount| {
                mount
                    .source
                    .map(std::path::PathBuf::from)
                    .ok_or(DomainError::Unavailable("container bind mounts"))
            })
            .collect()
    }

    async fn control(&self, project: &ComposeProject, action: ContainerAction) -> Result<(), DomainError> {
        let docker = self.docker()?;
        let mut ids: Vec<String> = self
            .project_containers(project)
            .await?
            .into_iter()
            .filter_map(|c| c.id)
            .collect();
        if ids.is_empty() {
            return Err(DomainError::NotFound(format!("containers of {project}")));
        }
        // Start in creation order so dependencies come up first; stop in reverse.
        // shortcut: ignores depends_on conditions (healthy, completed); Compose up handles those on install.
        if action == ContainerAction::Stop {
            ids.reverse();
        }
        for id in &ids {
            let result = match action {
                ContainerAction::Start => docker
                    .start_container(id, None::<StartContainerOptions>)
                    .await
                    .map(drop),
                ContainerAction::Stop => docker
                    .stop_container(id, None::<StopContainerOptions>)
                    .await
                    .map(drop),
                ContainerAction::Restart => {
                    docker
                        .restart_container(id, None::<RestartContainerOptions>)
                        .await
                }
            };
            result.map_err(map_err)?;
        }
        super::docker_control::confirm(self, project, &ids, action).await
    }

    async fn prepare_dependency(
        &self,
        project: &ComposeProject,
        remaining: std::time::Duration,
    ) -> Result<bool, DomainError> {
        super::docker_dependency::prepare(self, project, remaining).await
    }

    async fn logs(&self, project: &ComposeProject, query: LogQuery) -> Result<LogLines, DomainError> {
        let docker = self.docker()?.clone();
        let tail = query.tail.get().to_string();
        let options = LogsOptionsBuilder::new()
            .stdout(true)
            .stderr(true)
            .follow(query.follow)
            .tail(&tail)
            .build();
        let streams = self
            .project_containers(project)
            .await?
            .into_iter()
            .filter_map(|c| {
                let id = c.id.clone()?;
                let service = service_name(&c);
                let lines = docker
                    .logs(&id, Some(options.clone()))
                    .map_err(map_err)
                    .map_ok(move |out| stream::iter(split_lines(&service, out).into_iter().map(Ok)))
                    .try_flatten();
                Some(lines.boxed())
            });
        Ok(LogLines::new(stream::select_all(streams)))
    }

    async fn stats(&self, project: &ComposeProject) -> Result<Vec<ContainerUsage>, DomainError> {
        let docker = self.docker()?;
        let running: Vec<ContainerSummary> = self
            .project_containers(project)
            .await?
            .into_iter()
            .filter(|c| c.state == Some(ContainerSummaryStateEnum::RUNNING))
            .collect();
        // Not one-shot: Docker then fills `precpu_stats`, which the CPU share needs.
        let options = StatsOptionsBuilder::new().stream(false).one_shot(false).build();
        stream::iter(running)
            .map(|c| {
                let options = options.clone();
                async move {
                    let id = c.id.clone().unwrap_or_default();
                    let sample = docker.stats(&id, Some(options)).next().await;
                    let stats = match sample {
                        Some(Ok(s)) => to_stats(&s),
                        Some(Err(e)) => return Err(map_err(e)),
                        None => ContainerStats::default(),
                    };
                    Ok(ContainerUsage {
                        name: container_name(&c),
                        service: label(&c, SERVICE_LABEL),
                        stats,
                    })
                }
            })
            .buffer_unordered(STATS_CONCURRENCY)
            .try_collect()
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a Docker daemon: `sudo -E cargo test -p lar-infrastructure -- --ignored docker_`.
    #[tokio::test]
    #[ignore = "needs a running Docker daemon"]
    async fn docker_lists_containers() {
        let engine = BollardEngine::connect();
        engine.list_containers().await.unwrap();
        let project = lar_domain::apps::AppId::parse("does-not-exist")
            .unwrap()
            .project();
        assert!(engine.stats(&project).await.unwrap().is_empty());
        let err = engine
            .control(&project, ContainerAction::Start)
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)));
    }
}
