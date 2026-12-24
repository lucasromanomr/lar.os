//! Use case: stop publishing a host name.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::cloudflare::{AppAddressStore, CloudflareCredential, Publication, TunnelStore};
use lar_domain::gateway::{Hostname, RouteRepository};

use super::{PublicationResources, TunnelLock};

/// Takes down an unmodified publication, then removes its owned local route and entry.
#[derive(Clone)]
pub struct Unpublish {
    pub(super) resources: PublicationResources,
    tokens: Arc<dyn CloudflareCredential>,
    tunnels: Arc<dyn TunnelStore>,
    pub(super) routes: Arc<dyn RouteRepository>,
    addresses: Arc<dyn AppAddressStore>,
    origin: String,
    pub(super) lock: TunnelLock,
}

impl std::fmt::Debug for Unpublish {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Unpublish").finish_non_exhaustive()
    }
}

impl Unpublish {
    /// Shares the origin and lock used when publishing a name.
    pub fn new(
        resources: PublicationResources,
        tokens: Arc<dyn CloudflareCredential>,
        tunnels: Arc<dyn TunnelStore>,
        routes: Arc<dyn RouteRepository>,
        addresses: Arc<dyn AppAddressStore>,
        origin: String,
        lock: TunnelLock,
    ) -> Self {
        Self {
            resources,
            tokens,
            tunnels,
            routes,
            addresses,
            origin,
            lock,
        }
    }

    /// Removes a publication unless it is the active LarOS app-address name.
    pub async fn execute(&self, id: i64) -> Result<(), DomainError> {
        let _turn = self.lock.acquire().await;
        let publication = self
            .resources
            .store
            .list()
            .await?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| DomainError::NotFound(format!("publication {id}")))?;
        if self.active_name().await?.as_ref() == Some(&publication.hostname) {
            return Err(DomainError::conflict(
                "app_addresses_name_in_use",
                "turn off app addresses before removing the chosen LarOS name",
            )
            .with("host", &publication.hostname));
        }
        self.remove_remote(&publication, false).await?;
        if let (Some(route), true) = (publication.route_id, publication.created_route) {
            match self.routes.delete(route).await {
                Ok(()) | Err(DomainError::NotFound(_)) => {}
                Err(e) => return Err(e),
            }
        }
        self.resources.store.delete(id).await
    }

    pub(super) async fn active_name(&self) -> Result<Option<Hostname>, DomainError> {
        Ok(self
            .addresses
            .load()
            .await?
            .map(|settings| settings.scope.laros_name().clone()))
    }

    // The caller holds the tunnel lock and has checked the active LarOS name.
    pub(super) async fn remove_remote(
        &self,
        publication: &Publication,
        retain_without_credentials: bool,
    ) -> Result<(), DomainError> {
        let credential = self.tokens.token().await?;
        let tunnel = self.tunnels.load().await?;
        let Some(token) = credential else {
            if retain_without_credentials && (publication.dns_record_id.is_some() || tunnel.is_some()) {
                return Err(super::connect_tunnel::missing_token());
            }
            return Ok(());
        };
        if let Some(tunnel) = &tunnel {
            match self
                .resources
                .api
                .remove_ingress(&token, tunnel, publication.hostname.as_str(), &self.origin)
                .await
            {
                Ok(()) | Err(DomainError::NotFound(_)) => {}
                Err(error) => return Err(error),
            }
        }
        self.resources
            .delete_dns(&token, tunnel.as_ref(), publication)
            .await
    }
}

#[cfg(test)]
#[path = "unpublish_tests.rs"]
pub(super) mod tests;
