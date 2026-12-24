//! Remove an uninstalled app's routes before attempting remote cleanup.

use std::collections::BTreeSet;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppPublicNames};
use lar_domain::gateway::{Hostname, RouteId};

use super::Unpublish;

/// Uses the publication cleanup rules for every gateway route owned by an app.
#[derive(Debug)]
pub struct CleanupAppPublicNames {
    unpublish: Unpublish,
}

impl CleanupAppPublicNames {
    /// Reuses the tunnel lock and stores used by Unpublish.
    pub fn new(unpublish: Unpublish) -> Self {
        Self { unpublish }
    }

    async fn delete_routes(&self, app: &AppId, removed: &mut BTreeSet<RouteId>) -> Result<(), DomainError> {
        let routes = self.unpublish.routes.list().await?;
        let mut failure = None;
        for route in routes
            .iter()
            .filter(|route| route.app_id.as_deref() == Some(app.as_str()))
        {
            match self.unpublish.routes.delete(route.id).await {
                Ok(()) | Err(DomainError::NotFound(_)) => {
                    removed.insert(route.id);
                }
                Err(error) => {
                    tracing::error!(app = %app, host = %route.hostname, %error, "could not delete app route");
                    failure.get_or_insert(error);
                }
            }
        }
        failure.map_or(Ok(()), Err)
    }

    async fn cleanup_publications(&self, removed: &BTreeSet<RouteId>) -> Result<Vec<Hostname>, DomainError> {
        let publications = self.unpublish.resources.store.list().await?;
        let related = publications
            .into_iter()
            .filter(|p| p.route_id.is_some_and(|id| removed.contains(&id)));
        let active = match self.unpublish.active_name().await {
            Ok(active) => active,
            Err(error) => {
                tracing::warn!(%error, "could not check the active LarOS name during app removal");
                return Ok(related.map(|p| p.hostname).collect());
            }
        };
        let mut pending = Vec::new();
        for publication in related {
            if active.as_ref() == Some(&publication.hostname) {
                continue;
            }
            let result = async {
                self.unpublish.remove_remote(&publication, true).await?;
                self.unpublish.resources.store.delete(publication.id).await
            }
            .await;
            if let Err(error) = result {
                tracing::warn!(host = %publication.hostname, %error, "app publication cleanup failed");
                pending.push(publication.hostname);
            }
        }
        Ok(pending)
    }
}

#[async_trait]
impl AppPublicNames for CleanupAppPublicNames {
    async fn remove(&self, app: &AppId) -> Result<Vec<Hostname>, DomainError> {
        let mut removed = BTreeSet::new();
        let local = self.delete_routes(app, &mut removed).await;
        if removed.is_empty() {
            return local.map(|()| Vec::new());
        }

        let _turn = self.unpublish.lock.acquire().await;
        // An in-flight Publish could have copied an app route before the first pass.
        let local = local.and(self.delete_routes(app, &mut removed).await);
        let remote = self.cleanup_publications(&removed).await;
        local?;
        remote
    }
}
