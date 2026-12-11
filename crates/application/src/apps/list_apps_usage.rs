use std::sync::Arc;

use futures_util::{StreamExt, TryStreamExt, stream};
use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppRepository, ContainerEngine};

use super::AppUsage;

/// How many apps are sampled at once. Each sample makes Docker wait about a
/// second for a CPU reading, so they overlap instead of queueing.
const CONCURRENCY: usize = 8;

/// The usage of one installed app.
#[derive(Debug, Clone, PartialEq)]
pub struct AppUsageEntry {
    pub id: AppId,
    pub usage: AppUsage,
}

/// Use case: CPU, memory and network of every installed app at once, for the
/// Monitor. A stopped app has no containers and reads zero.
#[derive(Clone)]
pub struct ListAppsUsage {
    repo: Arc<dyn AppRepository>,
    engine: Arc<dyn ContainerEngine>,
}

impl std::fmt::Debug for ListAppsUsage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListAppsUsage").finish_non_exhaustive()
    }
}

impl ListAppsUsage {
    pub fn new(repo: Arc<dyn AppRepository>, engine: Arc<dyn ContainerEngine>) -> Self {
        Self { repo, engine }
    }

    /// One entry per installed app, in the repository's order.
    pub async fn execute(&self) -> Result<Vec<AppUsageEntry>, DomainError> {
        let apps = self.repo.list().await?;
        stream::iter(apps)
            .map(|app| async move {
                let containers = self.engine.stats(&app.id.project()).await?;
                Ok(AppUsageEntry {
                    id: app.id,
                    usage: AppUsage::of(containers),
                })
            })
            .buffered(CONCURRENCY)
            .try_collect()
            .await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::{ContainerStats, ContainerUsage, NetworkTotals};

    use super::super::fakes::{Engine, Repo, app};
    use super::*;

    #[tokio::test]
    async fn lists_every_app_with_its_totals() {
        let engine = Engine {
            containers: Some(vec![]),
            usage: vec![ContainerUsage {
                name: "web".into(),
                service: None,
                stats: ContainerStats {
                    cpu_percent: 2.0,
                    memory_bytes: 10,
                    memory_limit_bytes: 100,
                    network: Some(NetworkTotals {
                        rx_bytes: 7,
                        tx_bytes: 3,
                    }),
                },
            }],
            ..Default::default()
        };
        let list = ListAppsUsage::new(Arc::new(Repo(vec![app("blog"), app("wiki")])), Arc::new(engine));
        let entries = list.execute().await.unwrap();
        let ids: Vec<_> = entries.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["blog", "wiki"]);
        assert_eq!(entries[0].usage.network.unwrap().rx_bytes, 7);
    }

    #[tokio::test]
    async fn docker_down_is_unavailable() {
        let list = ListAppsUsage::new(Arc::new(Repo(vec![app("blog")])), Arc::new(Engine::default()));
        assert!(matches!(
            list.execute().await,
            Err(DomainError::Unavailable("docker"))
        ));
    }

    #[tokio::test]
    async fn no_apps_needs_no_docker() {
        let list = ListAppsUsage::new(Arc::new(Repo(vec![])), Arc::new(Engine::default()));
        assert!(list.execute().await.unwrap().is_empty());
    }
}
