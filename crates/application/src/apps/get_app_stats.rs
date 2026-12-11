use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppRepository, ContainerEngine, ContainerUsage, NetworkTotals};

/// CPU, memory and network of an app: the sum, then each container.
#[derive(Debug, Clone, PartialEq)]
pub struct AppUsage {
    pub cpu_percent: f32,
    pub memory_bytes: u64,
    /// Traffic of the containers that have their own network; `None` when none has.
    pub network: Option<NetworkTotals>,
    pub containers: Vec<ContainerUsage>,
}

impl AppUsage {
    /// The app's totals from its running containers (none when it is stopped).
    pub fn of(containers: Vec<ContainerUsage>) -> Self {
        Self {
            cpu_percent: containers.iter().map(|c| c.stats.cpu_percent).sum(),
            memory_bytes: containers.iter().map(|c| c.stats.memory_bytes).sum(),
            network: NetworkTotals::sum(containers.iter().map(|c| c.stats.network)),
            containers,
        }
    }
}

/// Use case: current resource use of an installed app.
#[derive(Clone)]
pub struct GetAppStats {
    repo: Arc<dyn AppRepository>,
    engine: Arc<dyn ContainerEngine>,
}

impl std::fmt::Debug for GetAppStats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetAppStats").finish_non_exhaustive()
    }
}

impl GetAppStats {
    pub fn new(repo: Arc<dyn AppRepository>, engine: Arc<dyn ContainerEngine>) -> Self {
        Self { repo, engine }
    }

    pub async fn execute(&self, id: &AppId) -> Result<AppUsage, DomainError> {
        super::require(self.repo.as_ref(), id).await?;
        Ok(AppUsage::of(self.engine.stats(&id.project()).await?))
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::ContainerStats;

    use super::super::fakes::{Engine, Repo, app};
    use super::*;

    fn usage(name: &str, cpu: f32, mem: u64) -> ContainerUsage {
        ContainerUsage {
            name: name.into(),
            service: None,
            stats: ContainerStats {
                cpu_percent: cpu,
                memory_bytes: mem,
                memory_limit_bytes: 1000,
                network: Some(NetworkTotals {
                    rx_bytes: mem * 2,
                    tx_bytes: mem,
                }),
            },
        }
    }

    #[tokio::test]
    async fn sums_containers() {
        let engine = Engine {
            containers: Some(vec![]),
            usage: vec![usage("web", 1.5, 100), usage("db", 2.0, 300)],
            ..Default::default()
        };
        let stats = GetAppStats::new(Arc::new(Repo(vec![app("blog")])), Arc::new(engine));
        let u = stats.execute(&AppId::parse("blog").unwrap()).await.unwrap();
        assert_eq!(u.cpu_percent, 3.5);
        assert_eq!(u.memory_bytes, 400);
        assert_eq!(u.containers.len(), 2);
        assert_eq!(
            u.network,
            Some(NetworkTotals {
                rx_bytes: 800,
                tx_bytes: 400
            })
        );
    }

    #[tokio::test]
    async fn docker_down_is_unavailable() {
        let stats = GetAppStats::new(Arc::new(Repo(vec![app("blog")])), Arc::new(Engine::default()));
        let err = stats.execute(&AppId::parse("blog").unwrap()).await.unwrap_err();
        assert!(matches!(err, DomainError::Unavailable("docker")));
    }
}
