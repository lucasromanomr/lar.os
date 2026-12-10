//! [`TunnelConnector`] as a `cloudflared` container on the local Docker engine.

use std::collections::HashMap;

use async_trait::async_trait;
use bollard::Docker;
use bollard::errors::Error as DockerError;
use bollard::models::{
    ContainerCreateBody, ContainerStateStatusEnum, HostConfig, RestartPolicy, RestartPolicyNameEnum,
};
use bollard::query_parameters::{
    CreateContainerOptionsBuilder, CreateImageOptionsBuilder, RemoveContainerOptionsBuilder,
};
use futures_util::StreamExt;
use lar_domain::DomainError;
use lar_domain::cloudflare::{ConnectorState, TunnelConnector, TunnelToken};

/// Pinned connector image; bumped with LarOS, never `latest`.
const IMAGE: &str = "cloudflare/cloudflared";
const TAG: &str = "2026.12.0";
const NAME: &str = "lar-cloudflared";
/// Marks containers that belong to LarOS itself, so they never show up as apps.
const LABEL: (&str, &str) = (crate::apps::COMPONENT_LABEL, "cloudflare-tunnel");

/// Runs the connector with `--network host` (so `localhost` is LarOS), restart
/// `unless-stopped`, and the token only in the environment.
#[derive(Debug, Clone)]
pub struct DockerConnector {
    docker: Option<Docker>,
}

impl DockerConnector {
    /// Connects lazily: without Docker every call answers `DockerUnavailable`/`Unavailable`.
    pub fn connect() -> Self {
        Self {
            docker: Docker::connect_with_defaults().ok(),
        }
    }

    fn docker(&self) -> Result<&Docker, DomainError> {
        self.docker.as_ref().ok_or(DomainError::Unavailable("docker"))
    }
}

fn not_found(e: &DockerError) -> bool {
    matches!(e, DockerError::DockerResponseServerError { status_code: 404, .. })
}

fn docker_err(e: DockerError) -> DomainError {
    DomainError::external("docker", e)
}

/// The container definition. The token goes in `TUNNEL_TOKEN`, never in `cmd`,
/// so `docker ps` and process lists do not show it.
fn container(token: &TunnelToken) -> ContainerCreateBody {
    ContainerCreateBody {
        image: Some(format!("{IMAGE}:{TAG}")),
        cmd: Some(["tunnel", "--no-autoupdate", "run"].map(String::from).to_vec()),
        env: Some(vec![format!("TUNNEL_TOKEN={}", token.expose())]),
        labels: Some(HashMap::from([(LABEL.0.to_owned(), LABEL.1.to_owned())])),
        host_config: Some(HostConfig {
            network_mode: Some("host".to_owned()),
            restart_policy: Some(RestartPolicy {
                name: Some(RestartPolicyNameEnum::UNLESS_STOPPED),
                maximum_retry_count: None,
            }),
            ..HostConfig::default()
        }),
        ..ContainerCreateBody::default()
    }
}

fn state(status: Option<ContainerStateStatusEnum>) -> ConnectorState {
    match status {
        Some(ContainerStateStatusEnum::RUNNING) => ConnectorState::Running,
        Some(ContainerStateStatusEnum::RESTARTING) => ConnectorState::Restarting,
        _ => ConnectorState::Stopped,
    }
}

/// Pulls the pinned image only when Docker does not have it yet, so a
/// registry outage never blocks a token change while the image is cached.
async fn pull_if_missing(docker: &Docker) -> Result<(), DomainError> {
    let options = None::<bollard::query_parameters::InspectImageOptions>;
    match docker.inspect_image(&format!("{IMAGE}:{TAG}"), options).await {
        Ok(_) => return Ok(()),
        Err(e) if not_found(&e) => {}
        Err(e) => return Err(docker_err(e)),
    }
    let pull = CreateImageOptionsBuilder::new()
        .from_image(IMAGE)
        .tag(TAG)
        .build();
    let mut progress = docker.create_image(Some(pull), None, None);
    while let Some(step) = progress.next().await {
        step.map_err(docker_err)?;
    }
    Ok(())
}

#[async_trait]
impl TunnelConnector for DockerConnector {
    async fn state(&self) -> Result<ConnectorState, DomainError> {
        let Ok(docker) = self.docker() else {
            return Ok(ConnectorState::DockerUnavailable);
        };
        match docker.inspect_container(NAME, None).await {
            Ok(info) => Ok(state(info.state.and_then(|s| s.status))),
            Err(e) if not_found(&e) => Ok(ConnectorState::Absent),
            // Every way of not reaching the daemon, as the apps adapter sees it.
            Err(e) => match crate::apps::map_err(e) {
                DomainError::Unavailable(_) => Ok(ConnectorState::DockerUnavailable),
                other => Err(other),
            },
        }
    }

    async fn start(&self, token: &TunnelToken) -> Result<(), DomainError> {
        let docker = self.docker()?;
        pull_if_missing(docker).await?;
        self.stop().await?;
        let options = CreateContainerOptionsBuilder::new().name(NAME).build();
        docker
            .create_container(Some(options), container(token))
            .await
            .map_err(docker_err)?;
        docker
            .start_container(NAME, None)
            .await
            .map(drop)
            .map_err(docker_err)
    }

    async fn stop(&self) -> Result<(), DomainError> {
        let options = RemoveContainerOptionsBuilder::new().force(true).build();
        match self.docker()?.remove_container(NAME, Some(options)).await {
            Err(e) if !not_found(&e) => Err(docker_err(e)),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str =
        "eyJhIjoiYWNjIiwidCI6IjZmZjQyYWUyLTc2NWQtNGFkZi04MTEyLTMxYzU1YzE1NTFlZiIsInMiOiJjMlZqIn0=";

    #[test]
    fn token_only_in_the_environment() {
        let body = container(&TunnelToken::parse(TOKEN).unwrap());
        let cmd = body.cmd.unwrap().join(" ");
        assert_eq!(cmd, "tunnel --no-autoupdate run");
        assert_eq!(body.env.unwrap(), [format!("TUNNEL_TOKEN={TOKEN}")]);
        assert_eq!(body.image.unwrap(), "cloudflare/cloudflared:2026.12.0");
        let host = body.host_config.unwrap();
        assert_eq!(host.network_mode.as_deref(), Some("host"));
        assert_eq!(
            host.restart_policy.unwrap().name,
            Some(RestartPolicyNameEnum::UNLESS_STOPPED)
        );
        assert_eq!(body.labels.unwrap()["lar.component"], "cloudflare-tunnel");
    }

    #[test]
    fn states() {
        assert_eq!(
            state(Some(ContainerStateStatusEnum::RUNNING)),
            ConnectorState::Running
        );
        assert_eq!(
            state(Some(ContainerStateStatusEnum::RESTARTING)),
            ConnectorState::Restarting
        );
        assert_eq!(
            state(Some(ContainerStateStatusEnum::EXITED)),
            ConnectorState::Stopped
        );
    }

    #[tokio::test]
    async fn without_docker() {
        let c = DockerConnector { docker: None };
        assert_eq!(c.state().await.unwrap(), ConnectorState::DockerUnavailable);
        assert!(matches!(c.stop().await, Err(DomainError::Unavailable("docker"))));
    }
}
