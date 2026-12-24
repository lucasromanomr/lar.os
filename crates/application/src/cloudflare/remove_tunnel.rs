//! Use case: disconnect a tunnel, optionally deleting it from Cloudflare.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    AppAddressStore, CloudflareCredential, TunnelAdmin, TunnelConnector, TunnelStore, TunnelToken,
};

use super::connect_tunnel::missing_token;
use super::{PublicationResources, TunnelLock};
use crate::gateway::ProxyTrust;

/// Stops the connector and forgets the token. Publications stay saved.
#[derive(Clone)]
pub struct RemoveTunnel {
    store: Arc<dyn TunnelStore>,
    connector: Arc<dyn TunnelConnector>,
    trust: ProxyTrust,
    lock: TunnelLock,
    credential: Arc<dyn CloudflareCredential>,
    admin: Arc<dyn TunnelAdmin>,
    app_addresses: Arc<dyn AppAddressStore>,
    publications: PublicationResources,
}

impl std::fmt::Debug for RemoveTunnel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoveTunnel").finish_non_exhaustive()
    }
}

impl RemoveTunnel {
    /// Uses the shared tunnel lock for local and remote removal.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        store: Arc<dyn TunnelStore>,
        connector: Arc<dyn TunnelConnector>,
        trust: ProxyTrust,
        lock: TunnelLock,
        credential: Arc<dyn CloudflareCredential>,
        admin: Arc<dyn TunnelAdmin>,
        app_addresses: Arc<dyn AppAddressStore>,
        publications: PublicationResources,
    ) -> Self {
        Self {
            store,
            connector,
            trust,
            lock,
            credential,
            admin,
            app_addresses,
            publications,
        }
    }

    /// Disconnects locally. Remote deletion is available only for LarOS-created tunnels.
    pub async fn execute(&self, delete_on_cloudflare: bool) -> Result<(), DomainError> {
        let _turn = self.lock.acquire().await;
        let remote = if delete_on_cloudflare {
            let tunnel = self.owned_tunnel().await?;
            // The wildcard record and rule would point at a tunnel that no longer exists.
            if self.app_addresses.load().await?.is_some() {
                return Err(DomainError::conflict(
                    "app_addresses_tunnel_in_use",
                    "turn off app addresses before deleting the tunnel from Cloudflare",
                ));
            }
            let token = self.credential.token().await?.ok_or_else(missing_token)?;
            self.delete_publication_dns(&tunnel, &token).await?;
            Some((tunnel, token))
        } else {
            None
        };

        // Stop trusting the header first: from here on loopback is just loopback.
        let trusted = self.trust.cloudflare();
        self.trust.set_cloudflare(false);
        if let Err(error) = self.connector.stop().await {
            self.trust.set_cloudflare(trusted);
            return Err(error);
        }
        if let Some((tunnel, token)) = remote
            && let Err(error) = self.delete_remote(&tunnel, &token).await
        {
            self.trust.set_cloudflare(trusted);
            if self.connector.start(&tunnel).await.is_err() {
                tracing::error!("could not restart the connector after Cloudflare tunnel deletion failed");
            }
            return Err(error);
        }

        // If SQLite fails after remote deletion, leave the connector stopped.
        // A retry can clear the saved token since deleting an absent tunnel succeeds.
        self.store.clear().await
    }

    async fn owned_tunnel(&self) -> Result<TunnelToken, DomainError> {
        if self.store.created_by_laros().await?
            && let Some(tunnel) = self.store.load().await?
        {
            return Ok(tunnel);
        }
        Err(DomainError::conflict(
            "cloudflare_tunnel_not_ours",
            "LarOS did not create the saved tunnel",
        ))
    }

    async fn delete_publication_dns(
        &self,
        tunnel: &TunnelToken,
        token: &ApiToken,
    ) -> Result<(), DomainError> {
        for publication in self.publications.store.list().await? {
            self.publications.delete_dns(token, Some(tunnel), &publication).await.map_err(|error| {
                tracing::warn!(host = %publication.hostname, %error, "could not clean up publication DNS before tunnel deletion");
                DomainError::unavailable_rule(
                    "cloudflare_tunnel_dns_delete_failed",
                    "Cloudflare could not remove a publication's DNS record before deleting the tunnel",
                ).with("host", &publication.hostname)
            })?;
        }
        Ok(())
    }

    async fn delete_remote(&self, tunnel: &TunnelToken, token: &ApiToken) -> Result<(), DomainError> {
        let result = async {
            self.admin
                .clean_connections(token, tunnel.account_id(), tunnel.tunnel_id())
                .await?;
            self.admin
                .delete(token, tunnel.account_id(), tunnel.tunnel_id())
                .await
        }
        .await;
        result.map_err(|error| match error.code() {
            Some("cloudflare_tunnel_permission") => error,
            _ => DomainError::unavailable_rule(
                "cloudflare_tunnel_delete_failed",
                "Cloudflare could not delete the tunnel",
            ),
        })
    }
}
