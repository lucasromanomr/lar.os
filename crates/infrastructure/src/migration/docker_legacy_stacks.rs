//! Parks the old system's containers while LarOS takes an app over, and puts them
//! back if that fails. Nothing is deleted: a parked container keeps its
//! filesystem and settings and can be started again by hand.

use std::collections::HashMap;

use async_trait::async_trait;
use bollard::Docker;
use bollard::models::{
    ContainerSummary, ContainerSummaryStateEnum, ContainerUpdateBody, RestartPolicy, RestartPolicyNameEnum,
};
use bollard::query_parameters::{
    InspectContainerOptions, ListContainersOptionsBuilder, RenameContainerOptionsBuilder,
    StartContainerOptions, StopContainerOptions,
};
use lar_domain::DomainError;
use lar_domain::migration::LegacyStacks;

use crate::apps::{PROJECT_LABEL, map_err};

/// Put between a parked container's old name and its old restart policy, so
/// restoring needs no state of its own: `jellyfin.homeio-parked.unless-stopped`.
const PARKED: &str = ".homeio-parked.";

/// The old system's Compose projects, through the Docker Engine API.
#[derive(Debug, Clone)]
pub struct DockerLegacyStacks {
    docker: Option<Docker>,
}

impl DockerLegacyStacks {
    pub fn connect() -> Self {
        let docker = Docker::connect_with_defaults()
            .inspect_err(|e| tracing::warn!(error = %e, "docker client not created"))
            .ok();
        Self { docker }
    }

    fn docker(&self) -> Result<&Docker, DomainError> {
        self.docker.as_ref().ok_or(DomainError::Unavailable("docker"))
    }

    async fn containers(&self, project: &str) -> Result<Vec<ContainerSummary>, DomainError> {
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

    async fn set_restart(&self, id: &str, policy: RestartPolicyNameEnum) -> Result<(), DomainError> {
        let body = ContainerUpdateBody {
            restart_policy: Some(RestartPolicy {
                name: Some(policy),
                maximum_retry_count: None,
            }),
            ..ContainerUpdateBody::default()
        };
        self.docker()?.update_container(id, body).await.map_err(map_err)
    }

    async fn rename(&self, id: &str, name: &str) -> Result<(), DomainError> {
        let options = RenameContainerOptionsBuilder::new().name(name).build();
        self.docker()?
            .rename_container(id, options)
            .await
            .map_err(map_err)
    }
}

#[async_trait]
impl LegacyStacks for DockerLegacyStacks {
    async fn park(&self, project: &str) -> Result<usize, DomainError> {
        let docker = self.docker()?;
        let mut parked = 0;
        // Stop in reverse creation order, so dependents stop before what they need.
        for c in self.containers(project).await?.iter().rev() {
            let (Some(id), Some(name)) = (&c.id, first_name(c)) else {
                continue;
            };
            if name.contains(PARKED) {
                continue;
            }
            let info = docker
                .inspect_container(id, None::<InspectContainerOptions>)
                .await
                .map_err(map_err)?;
            let policy = info
                .host_config
                .and_then(|h| h.restart_policy)
                .and_then(|p| p.name)
                .unwrap_or(RestartPolicyNameEnum::NO);
            // Without this, Docker would start an `always` container again on its next restart.
            self.set_restart(id, RestartPolicyNameEnum::NO).await?;
            if c.state == Some(ContainerSummaryStateEnum::RUNNING) {
                docker
                    .stop_container(id, None::<StopContainerOptions>)
                    .await
                    .map_err(map_err)?;
            }
            self.rename(id, &parked_name(name, policy)).await?;
            parked += 1;
        }
        Ok(parked)
    }

    async fn restore(&self, project: &str) -> Result<(), DomainError> {
        let docker = self.docker()?;
        for c in self.containers(project).await? {
            let (Some(id), Some(name)) = (&c.id, first_name(&c)) else {
                continue;
            };
            let Some((old, policy)) = unparked(name) else {
                continue;
            };
            self.rename(id, old).await?;
            self.set_restart(id, policy).await?;
            // shortcut: starts every parked container, also ones that were stopped before parking.
            docker
                .start_container(id, None::<StartContainerOptions>)
                .await
                .map_err(map_err)?;
        }
        Ok(())
    }
}

/// The container's name without Docker's leading `/`.
fn first_name(c: &ContainerSummary) -> Option<&str> {
    c.names.as_ref()?.first().map(|n| n.trim_start_matches('/'))
}

fn parked_name(name: &str, policy: RestartPolicyNameEnum) -> String {
    let policy = match policy {
        RestartPolicyNameEnum::EMPTY => RestartPolicyNameEnum::NO,
        other => other,
    };
    format!("{name}{PARKED}{policy}")
}

fn unparked(name: &str) -> Option<(&str, RestartPolicyNameEnum)> {
    let (old, policy) = name.rsplit_once(PARKED)?;
    Some((old, policy.parse().unwrap_or(RestartPolicyNameEnum::NO)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parked_name_keeps_the_old_name_and_restart_policy() {
        let parked = parked_name("jellyfin", RestartPolicyNameEnum::UNLESS_STOPPED);
        assert_eq!(parked, "jellyfin.homeio-parked.unless-stopped");
        assert_eq!(
            unparked(&parked),
            Some(("jellyfin", RestartPolicyNameEnum::UNLESS_STOPPED))
        );
    }

    #[test]
    fn an_empty_policy_comes_back_as_no() {
        let parked = parked_name("db", RestartPolicyNameEnum::EMPTY);
        assert_eq!(unparked(&parked), Some(("db", RestartPolicyNameEnum::NO)));
    }

    #[test]
    fn names_that_were_never_parked_are_left_alone() {
        assert_eq!(unparked("jellyfin"), None);
    }
}
