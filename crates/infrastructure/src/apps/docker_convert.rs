//! Pure conversions from Docker API models to domain types, kept apart from
//! the engine so they can be tested without a daemon.

use std::collections::BTreeSet;

use bollard::container::LogOutput;
use bollard::errors::Error as DockerError;
use bollard::models::{ContainerStatsResponse, ContainerSummary, ContainerSummaryStateEnum};
use lar_domain::DomainError;
use lar_domain::apps::{AppContainer, ContainerState, ContainerStats, LogLine, LogSource, PublishedPort};

pub(crate) const PROJECT_LABEL: &str = "com.docker.compose.project";
pub(crate) const SERVICE_LABEL: &str = "com.docker.compose.service";
/// Set on containers that are part of LarOS itself (the Cloudflare connector):
/// never an app, so never listed as one.
pub(crate) const COMPONENT_LABEL: &str = "lar.component";

pub(crate) fn map_err(e: DockerError) -> DomainError {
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

pub(super) fn label(c: &ContainerSummary, key: &str) -> Option<String> {
    c.labels.as_ref()?.get(key).cloned()
}

pub(super) fn container_name(c: &ContainerSummary) -> String {
    c.names
        .as_ref()
        .and_then(|n| n.first())
        .map(|n| n.trim_start_matches('/').to_owned())
        .or_else(|| c.id.as_ref().map(|id| id.chars().take(12).collect()))
        .unwrap_or_default()
}

pub(super) fn service_name(c: &ContainerSummary) -> String {
    label(c, SERVICE_LABEL).unwrap_or_else(|| container_name(c))
}

pub(super) fn to_state(s: Option<ContainerSummaryStateEnum>) -> ContainerState {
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

/// `None` for a container without an id or one of LarOS's own components.
pub(super) fn to_container(c: ContainerSummary) -> Option<AppContainer> {
    if label(&c, COMPONENT_LABEL).is_some() {
        return None;
    }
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
pub(super) fn split_lines(service: &str, out: LogOutput) -> Vec<LogLine> {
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
pub(super) fn to_stats(s: &ContainerStatsResponse) -> ContainerStats {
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
    // Page cache the kernel can drop is not the app's memory. Like `docker stats`:
    // cgroup v1 `total_inactive_file` (includes child cgroups) first, then v2 `inactive_file`.
    let cache = memory
        .and_then(|m| m.stats.as_ref())
        .and_then(|st| {
            st.get("total_inactive_file")
                .or_else(|| st.get("inactive_file"))
                .copied()
        })
        .unwrap_or(0);
    ContainerStats {
        cpu_percent,
        memory_bytes: usage.saturating_sub(cache),
        memory_limit_bytes: memory.and_then(|m| m.limit).unwrap_or(0),
        network: super::docker_traffic::to_network(s),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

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
    fn lar_components_are_not_apps() {
        let mut s = summary();
        s.labels = Some(HashMap::from([(
            COMPONENT_LABEL.to_owned(),
            "cloudflare-tunnel".to_owned(),
        )]));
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
        let v1 = ContainerStatsResponse {
            memory_stats: Some(ContainerMemoryStats {
                usage: Some(1_000),
                stats: Some(HashMap::from([
                    ("inactive_file".to_owned(), 100),
                    ("total_inactive_file".to_owned(), 300),
                ])),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(to_stats(&v1).memory_bytes, 700);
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
}
