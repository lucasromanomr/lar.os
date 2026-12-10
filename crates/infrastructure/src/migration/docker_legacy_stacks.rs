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
use lar_domain::migration::{LegacyStacks, RunningImage};

use crate::apps::{PROJECT_LABEL, map_err};

/// Put between a parked container's old name and its old restart policy.
const PARKED: &str = lar_domain::migration::PARKED_MARKER;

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

    async fn set_restart(&self, id: &str, policy: Policy) -> Result<(), DomainError> {
        let body = ContainerUpdateBody {
            restart_policy: Some(RestartPolicy {
                name: Some(policy.name),
                maximum_retry_count: (policy.retries > 0).then_some(policy.retries),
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
            let policy = Policy::of(info.host_config.and_then(|h| h.restart_policy));
            // Renamed first: the name is the recovery marker that holds the old policy,
            // so a failure in any later step leaves something `restore` can find.
            self.rename(id, &parked_name(name, policy)).await?;
            // Without this, Docker would start an `always` container again on its next restart.
            self.set_restart(id, Policy::NONE).await?;
            if c.state == Some(ContainerSummaryStateEnum::RUNNING) {
                docker
                    .stop_container(id, None::<StopContainerOptions>)
                    .await
                    .map_err(map_err)?;
            }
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
            // The marker goes last, so a failed step can be retried; each step
            // tolerates being done twice.
            self.set_restart(id, policy).await?;
            // shortcut: starts every parked container, also ones that were stopped before parking.
            if c.state != Some(ContainerSummaryStateEnum::RUNNING) {
                docker
                    .start_container(id, None::<StartContainerOptions>)
                    .await
                    .map_err(map_err)?;
            }
            self.rename(id, old).await?;
        }
        Ok(())
    }

    async fn images(&self, project: &str) -> Result<Vec<RunningImage>, DomainError> {
        let containers = self.containers(project).await?;
        super::legacy_images::running_images(self.docker()?, &containers).await
    }
}

/// A container's restart policy, kept whole in its parked name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Policy {
    name: RestartPolicyNameEnum,
    /// `on-failure`'s retry limit; 0 means none.
    retries: i64,
}

impl Policy {
    const NONE: Self = Self {
        name: RestartPolicyNameEnum::NO,
        retries: 0,
    };

    fn of(policy: Option<RestartPolicy>) -> Self {
        let Some(policy) = policy else { return Self::NONE };
        let name = match policy.name {
            None | Some(RestartPolicyNameEnum::EMPTY) => RestartPolicyNameEnum::NO,
            Some(other) => other,
        };
        Self {
            name,
            retries: policy.maximum_retry_count.unwrap_or(0).max(0),
        }
    }
}

/// The container's name without Docker's leading `/`.
fn first_name(c: &ContainerSummary) -> Option<&str> {
    c.names.as_ref()?.first().map(|n| n.trim_start_matches('/'))
}

/// `jellyfin.homeio-parked.unless-stopped`, or `db.homeio-parked.on-failure.5`
/// when the policy has a retry limit.
fn parked_name(name: &str, policy: Policy) -> String {
    match policy.retries {
        0 => format!("{name}{PARKED}{}", policy.name),
        n => format!("{name}{PARKED}{}.{n}", policy.name),
    }
}

fn unparked(name: &str) -> Option<(&str, Policy)> {
    let (old, rest) = name.rsplit_once(PARKED)?;
    let (policy, retries) = rest.split_once('.').unwrap_or((rest, "0"));
    Some((
        old,
        Policy {
            name: policy.parse().unwrap_or(RestartPolicyNameEnum::NO),
            retries: retries.parse().unwrap_or(0),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(name: RestartPolicyNameEnum, retries: i64) -> Policy {
        Policy { name, retries }
    }

    #[test]
    fn a_parked_name_keeps_the_old_name_and_restart_policy() {
        let parked = parked_name("jellyfin", policy(RestartPolicyNameEnum::UNLESS_STOPPED, 0));
        assert_eq!(parked, "jellyfin.homeio-parked.unless-stopped");
        assert_eq!(
            unparked(&parked),
            Some(("jellyfin", policy(RestartPolicyNameEnum::UNLESS_STOPPED, 0)))
        );
    }

    #[test]
    fn a_parked_name_keeps_the_retry_limit() {
        let on_failure = Policy::of(Some(RestartPolicy {
            name: Some(RestartPolicyNameEnum::ON_FAILURE),
            maximum_retry_count: Some(5),
        }));
        let parked = parked_name("db", on_failure);
        assert_eq!(parked, "db.homeio-parked.on-failure.5");
        assert_eq!(unparked(&parked), Some(("db", on_failure)));
    }

    #[test]
    fn an_empty_policy_comes_back_as_no() {
        let empty = Policy::of(Some(RestartPolicy {
            name: Some(RestartPolicyNameEnum::EMPTY),
            maximum_retry_count: None,
        }));
        let parked = parked_name("db", empty);
        assert_eq!(unparked(&parked), Some(("db", Policy::NONE)));
    }

    #[test]
    fn names_that_were_never_parked_are_left_alone() {
        assert_eq!(unparked("jellyfin"), None);
    }
}
