use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, Container, ContainerEngine, ContainerState, ContainerStats};

/// A container with its live usage, when it runs.
#[derive(Debug, Clone, PartialEq)]
pub struct ContainerUsage {
    pub container: Container,
    pub stats: Option<ContainerStats>,
}

/// Use case: containers Lar did not install (started by hand or by another tool).
#[derive(Clone)]
pub struct ListContainers {
    engine: Arc<dyn ContainerEngine>,
}

impl std::fmt::Debug for ListContainers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListContainers").finish_non_exhaustive()
    }
}

impl ListContainers {
    pub fn new(engine: Arc<dyn ContainerEngine>) -> Self {
        Self { engine }
    }

    pub async fn execute(&self) -> Result<Vec<ContainerUsage>, DomainError> {
        let mut loose: Vec<Container> = self
            .engine
            .list()
            .await?
            .into_iter()
            .filter(|c| c.project.as_deref().and_then(AppId::from_project).is_none())
            .collect();
        loose.sort_by(|a, b| a.name.cmp(&b.name));
        let running: Vec<_> = loose
            .iter()
            .filter(|c| c.state == ContainerState::Running)
            .map(|c| c.id.clone())
            .collect();
        let mut stats = if running.is_empty() {
            Default::default()
        } else {
            self.engine.stats(&running).await?
        };
        Ok(loose
            .into_iter()
            .map(|container| ContainerUsage {
                stats: stats.remove(&container.id),
                container,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::fakes::{FakeEngine, container};

    #[tokio::test]
    async fn lists_only_containers_outside_lar_projects() {
        let engine = FakeEngine {
            containers: vec![
                container("web", Some("lar-jellyfin"), ContainerState::Running, None),
                container("zeta", None, ContainerState::Exited, None),
                container("alpha", Some("immich"), ContainerState::Running, None),
            ],
            ..FakeEngine::default()
        };
        let list = ListContainers::new(Arc::new(engine)).execute().await.unwrap();
        let names: Vec<_> = list.iter().map(|c| c.container.name.as_str()).collect();
        assert_eq!(names, ["alpha", "zeta"]);
        assert!(list[0].stats.is_some());
        assert!(list[1].stats.is_none());
    }
}
