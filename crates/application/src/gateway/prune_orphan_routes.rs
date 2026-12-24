//! Local startup cleanup for routes left by older app removals.

use std::collections::BTreeSet;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::AppRepository;
use lar_domain::gateway::RouteRepository;

/// Removes stored routes owned by apps that are no longer installed.
pub struct PruneOrphanRoutes {
    apps: Arc<dyn AppRepository>,
    routes: Arc<dyn RouteRepository>,
}

impl std::fmt::Debug for PruneOrphanRoutes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PruneOrphanRoutes").finish_non_exhaustive()
    }
}

impl PruneOrphanRoutes {
    /// Uses the installed app records as the source of truth.
    pub fn new(apps: Arc<dyn AppRepository>, routes: Arc<dyn RouteRepository>) -> Self {
        Self { apps, routes }
    }

    /// Runs before serving requests. Reports failures after trying all known orphans.
    pub async fn execute(&self) -> Result<(), DomainError> {
        let installed: BTreeSet<_> = self
            .apps
            .list()
            .await?
            .into_iter()
            .map(|app| app.id.to_string())
            .collect();
        let mut failure = None;
        for route in self.routes.list().await? {
            if route.app_id.as_ref().is_none_or(|id| installed.contains(id)) {
                continue;
            }
            match self.routes.delete(route.id).await {
                Ok(()) => tracing::info!(host = %route.hostname, "removed orphaned gateway route"),
                Err(DomainError::NotFound(_)) => {}
                Err(error) => {
                    tracing::warn!(host = %route.hostname, %error, "could not remove orphaned gateway route");
                    failure.get_or_insert(error);
                }
            }
        }
        failure.map_or(Ok(()), Err)
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use lar_domain::apps::{AppId, InstalledApp};

    use super::*;
    use crate::apps::fakes::{Repo, app};
    use crate::gateway::fake::{FakeRoutes, new_route};

    struct UnreadableApps;

    #[async_trait]
    impl AppRepository for UnreadableApps {
        async fn list(&self) -> Result<Vec<InstalledApp>, DomainError> {
            Err(DomainError::Unavailable("installed apps"))
        }
        async fn get(&self, _: &AppId) -> Result<Option<InstalledApp>, DomainError> {
            unreachable!()
        }
        async fn save(&self, _: &InstalledApp) -> Result<(), DomainError> {
            unreachable!()
        }
        async fn delete(&self, _: &AppId) -> Result<bool, DomainError> {
            unreachable!()
        }
    }

    #[tokio::test]
    async fn prunes_only_app_owned_orphans_after_reading_installed_apps() {
        let routes = Arc::new(FakeRoutes::default());
        let mut orphan = new_route("orphan.example.com");
        orphan.app_id = Some("gone".into());
        routes.insert(orphan).await.unwrap();
        let mut installed = new_route("installed.example.com");
        installed.app_id = Some("installed".into());
        let installed = routes.insert(installed).await.unwrap();
        let manual = routes.insert(new_route("manual.example.com")).await.unwrap();

        assert!(
            PruneOrphanRoutes::new(Arc::new(UnreadableApps), routes.clone())
                .execute()
                .await
                .is_err()
        );
        assert_eq!(routes.list().await.unwrap().len(), 3);

        let apps = Arc::new(Repo(vec![app("installed")]));
        PruneOrphanRoutes::new(apps, routes.clone())
            .execute()
            .await
            .unwrap();
        assert_eq!(routes.list().await.unwrap(), [installed, manual]);
    }
}
