use std::collections::{BTreeSet, HashMap};

use async_trait::async_trait;
use bollard::Docker;
use bollard::container::LogOutput;
use bollard::errors::Error as DockerError;
use bollard::models::{ContainerStatsResponse, ContainerSummary, ContainerSummaryStateEnum};
use bollard::query_parameters::{
    ListContainersOptionsBuilder, LogsOptionsBuilder, RestartContainerOptions, StartContainerOptions,
    StatsOptionsBuilder, StopContainerOptions,
};
use futures_util::{StreamExt, TryStreamExt, stream};
use lar_domain::DomainError;
use lar_domain::apps::{
    AppContainer, ComposeProject, ContainerAction, ContainerEngine, ContainerState, ContainerStats,
    ContainerUsage, LogLine, LogLines, LogQuery, LogSource, PublishedPort,
};

const PROJECT_LABEL: &str = "com.docker.compose.project";
const SERVICE_LABEL: &str = "com.docker.compose.service";
/// Stats calls run at the same time per request; each takes about a second
/// because Docker samples CPU twice.
const STATS_CONCURRENCY: usize = 4;

/// Docker through its Engine API (`DOCKER_HOST`, or the local socket).
///
/// The client connects lazily, so a server without Docker still starts; every
/// call then answers `Unavailable("docker")`.
#[derive(Debug, Clone)]
pub struct BollardEngine {
    docker: Option<Docker>,
}

impl BollardEngine {
    pub fn connect() -> Self {
        let docker = Docker::connect_with_defaults()
            .inspect_err(|e| tracing::warn!(error = %e, "docker client not created"))
            .ok();
        Self { docker }
    }

    fn docker(&self) -> Result<&Docker, DomainError> {
        self.docker.as_ref().ok_or(DomainError::Unavailable("docker"))
    }

    /// Containers of one Compose project, oldest first (Compose creates dependencies first).
    async fn project_containers(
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
    async fn list_containers(&self) -> Result<Vec<AppContainer>, DomainError> {
        let options = ListContainersOptionsBuilder::new().all(true).build();
        let list = self
            .docker()?
            .list_containers(Some(options))
            .await
            .map_err(map_err)?;
        Ok(list.into_iter().filter_map(to_container).collect())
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
        Ok(())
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

fn map_err(e: DockerError) -> DomainError {
    match e {
        DockerError::SocketNotFoundError(_)
        | DockerError::HyperLegacyError { .. }
        | DockerError::IOError { .. }
        | DockerError::RequestTimeoutError => DomainError::Unavailable("docker"),
        DockerError::DockerResponseServerError { status_code: 404, .. } => {
            DomainError::NotFound("container".into())
        }
        DockerError::DockerResponseServerError {
            status_code: 409,
            message,
        } => DomainError::Conflict(message),
        other => DomainError::external("docker", other),
    }
}

fn label(c: &ContainerSummary, key: &str) -> Option<String> {
    c.labels.as_ref()?.get(key).cloned()
}

fn container_name(c: &ContainerSummary) -> String {
    c.names
        .as_ref()
        .and_then(|n| n.first())
        .map(|n| n.trim_start_matches('/').to_owned())
        .or_else(|| c.id.as_ref().map(|id| id.chars().take(12).collect()))
        .unwrap_or_default()
}

fn service_name(c: &ContainerSummary) -> String {
    label(c, SERVICE_LABEL).unwrap_or_else(|| container_name(c))
}

fn to_state(s: Option<ContainerSummaryStateEnum>) -> ContainerState {
    use ContainerSummaryStateEnum as S;
    match s {
        Some(S::RUNNING) => ContainerState::Running,
        Some(S::PAUSED) => ContainerState::Paused,
        Some(S::RESTARTING) => ContainerState::Restarting,
        Some(S::REMOVING) => ContainerState::Removing,
        Some(S::DEAD) => ContainerState::Dead,
        Some(S::CREATED) => ContainerState::Created,
        Some(S::EXITED | S::STOPPED | S::STOPPING | S::EMPTY) | None => ContainerState::Exited,
    }
}

fn to_container(c: ContainerSummary) -> Option<AppContainer> {
    // Docker lists the same binding once per address family; keep one of each.
    let ports: BTreeSet<(u16, u16, String)> = c
        .ports
        .iter()
        .flatten()
        .filter_map(|p| {
            let protocol = p.typ.map_or_else(|| "tcp".to_owned(), |t| t.to_string());
            Some((p.public_port?, p.private_port, protocol))
        })
        .collect();
    Some(AppContainer {
        name: container_name(&c),
        project: label(&c, PROJECT_LABEL),
        service: label(&c, SERVICE_LABEL),
        image: c.image.clone().unwrap_or_default(),
        state: to_state(c.state),
        status: c.status.clone().unwrap_or_default(),
        ports: ports
            .into_iter()
            .map(|(host_port, container_port, protocol)| PublishedPort {
                host_port,
                container_port,
                protocol,
            })
            .collect(),
        id: c.id?,
    })
}

/// Turns one chunk of output into lines.
// shortcut: a line Docker splits across two frames shows as two lines; rare for line-buffered apps.
fn split_lines(service: &str, out: LogOutput) -> Vec<LogLine> {
    let (source, bytes) = match out {
        LogOutput::StdErr { message } => (LogSource::Stderr, message),
        LogOutput::StdOut { message } | LogOutput::Console { message } | LogOutput::StdIn { message } => {
            (LogSource::Stdout, message)
        }
    };
    String::from_utf8_lossy(&bytes)
        .split_terminator('\n')
        .map(|line| LogLine {
            service: service.to_owned(),
            source,
            text: line.trim_end_matches('\r').to_owned(),
        })
        .collect()
}

/// CPU share and memory the way `docker stats` computes them.
fn to_stats(s: &ContainerStatsResponse) -> ContainerStats {
    let cpu = s.cpu_stats.as_ref();
    let pre = s.precpu_stats.as_ref();
    let total = |c: Option<&bollard::models::ContainerCpuStats>| {
        c.and_then(|c| c.cpu_usage.as_ref()?.total_usage).unwrap_or(0)
    };
    let system =
        |c: Option<&bollard::models::ContainerCpuStats>| c.and_then(|c| c.system_cpu_usage).unwrap_or(0);
    let cpu_delta = total(cpu).saturating_sub(total(pre));
    let system_delta = system(cpu).saturating_sub(system(pre));
    let cores = cpu
        .and_then(|c| {
            c.online_cpus.or_else(|| {
                c.cpu_usage
                    .as_ref()?
                    .percpu_usage
                    .as_ref()
                    .map(|v| v.len() as u32)
            })
        })
        .unwrap_or(1);
    let cpu_percent = if system_delta > 0 {
        (cpu_delta as f64 / system_delta as f64 * f64::from(cores) * 100.0) as f32
    } else {
        0.0
    };

    let memory = s.memory_stats.as_ref();
    let usage = memory.and_then(|m| m.usage).unwrap_or(0);
    // Page cache the kernel can drop is not the app's memory (cgroup v2, then v1 name).
    let cache = memory
        .and_then(|m| m.stats.as_ref())
        .and_then(|st| {
            st.get("inactive_file")
                .or_else(|| st.get("total_inactive_file"))
                .copied()
        })
        .unwrap_or(0);
    ContainerStats {
        cpu_percent,
        memory_bytes: usage.saturating_sub(cache),
        memory_limit_bytes: memory.and_then(|m| m.limit).unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use bollard::models::{
        ContainerCpuStats, ContainerCpuUsage, ContainerMemoryStats, PortSummary, PortSummaryTypeEnum,
    };
    use bytes::Bytes;

    use super::*;

    fn summary() -> ContainerSummary {
        let port = |public, typ| PortSummary {
            ip: Some("0.0.0.0".into()),
            private_port: 8096,
            public_port: public,
            typ,
        };
        ContainerSummary {
            id: Some("abc123".into()),
            names: Some(vec!["/jellyfin".into()]),
            image: Some("linuxserver/jellyfin:10".into()),
            state: Some(ContainerSummaryStateEnum::RUNNING),
            status: Some("Up 2 hours".into()),
            labels: Some(HashMap::from([
                (PROJECT_LABEL.to_owned(), "lar-jellyfin".to_owned()),
                (SERVICE_LABEL.to_owned(), "jellyfin".to_owned()),
            ])),
            ports: Some(vec![
                port(Some(8097), Some(PortSummaryTypeEnum::TCP)),
                port(Some(8097), Some(PortSummaryTypeEnum::TCP)), // the IPv6 twin
                port(None, Some(PortSummaryTypeEnum::TCP)),       // exposed, not published
            ]),
            created: Some(1),
            ..Default::default()
        }
    }

    #[test]
    fn converts_a_compose_container() {
        let c = to_container(summary()).unwrap();
        assert_eq!(c.name, "jellyfin");
        assert_eq!(c.project.as_deref(), Some("lar-jellyfin"));
        assert_eq!(c.service.as_deref(), Some("jellyfin"));
        assert_eq!(c.state, ContainerState::Running);
        assert_eq!(
            c.ports,
            [PublishedPort {
                host_port: 8097,
                container_port: 8096,
                protocol: "tcp".into()
            }]
        );
    }

    #[test]
    fn container_without_id_is_skipped() {
        let mut s = summary();
        s.id = None;
        assert!(to_container(s).is_none());
    }

    #[test]
    fn maps_states() {
        use ContainerSummaryStateEnum as S;
        assert_eq!(to_state(Some(S::RESTARTING)), ContainerState::Restarting);
        assert_eq!(to_state(Some(S::EXITED)), ContainerState::Exited);
        assert_eq!(to_state(None), ContainerState::Exited);
    }

    #[test]
    fn splits_chunks_into_lines() {
        let out = LogOutput::StdErr {
            message: Bytes::from_static(b"one\r\ntwo\n"),
        };
        let lines = split_lines("db", out);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "one");
        assert_eq!(lines[1].source, LogSource::Stderr);
        assert_eq!(lines[1].service, "db");
    }

    #[test]
    fn computes_stats_like_docker() {
        let cpu = |total, system| ContainerCpuStats {
            cpu_usage: Some(ContainerCpuUsage {
                total_usage: Some(total),
                ..Default::default()
            }),
            system_cpu_usage: Some(system),
            online_cpus: Some(4),
            ..Default::default()
        };
        let s = ContainerStatsResponse {
            cpu_stats: Some(cpu(300, 2_000)),
            precpu_stats: Some(cpu(100, 1_000)),
            memory_stats: Some(ContainerMemoryStats {
                usage: Some(1_000),
                limit: Some(8_000),
                stats: Some(HashMap::from([("inactive_file".to_owned(), 200)])),
                ..Default::default()
            }),
            ..Default::default()
        };
        let st = to_stats(&s);
        assert!((st.cpu_percent - 80.0).abs() < 1e-3, "{}", st.cpu_percent);
        assert_eq!(st.memory_bytes, 800);
        assert_eq!(st.memory_limit_bytes, 8_000);
        assert_eq!(
            to_stats(&ContainerStatsResponse::default()),
            ContainerStats::default()
        );
    }

    #[test]
    fn unreachable_daemon_is_unavailable() {
        let e = map_err(DockerError::SocketNotFoundError("/var/run/docker.sock".into()));
        assert!(matches!(e, DomainError::Unavailable("docker")));
        let e = map_err(DockerError::DockerResponseServerError {
            status_code: 404,
            message: "no such container".into(),
        });
        assert!(matches!(e, DomainError::NotFound(_)));
    }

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
