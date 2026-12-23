//! Use case: turn automatic app addresses off and clean up their owned resources.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::{AcmeSettingsStore, ApiToken};
use lar_domain::cloudflare::{AppAddressSettings, AppAddressStore, TunnelApi, TunnelStore, TunnelToken};

use super::TunnelLock;

/// Removes only the wildcard DNS and ingress resources created by LarOS.
#[derive(Clone)]
pub struct DisableAppAddresses {
    api: Arc<dyn TunnelApi>,
    tokens: Arc<dyn AcmeSettingsStore>,
    tunnels: Arc<dyn TunnelStore>,
    settings: Arc<dyn AppAddressStore>,
    lock: TunnelLock,
}

impl std::fmt::Debug for DisableAppAddresses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DisableAppAddresses").finish_non_exhaustive()
    }
}

impl DisableAppAddresses {
    /// Uses the same lock as enabling, publishing and tunnel changes.
    pub fn new(
        api: Arc<dyn TunnelApi>,
        tokens: Arc<dyn AcmeSettingsStore>,
        tunnels: Arc<dyn TunnelStore>,
        settings: Arc<dyn AppAddressStore>,
        lock: TunnelLock,
    ) -> Self {
        Self {
            api,
            tokens,
            tunnels,
            settings,
            lock,
        }
    }

    /// Turns the feature off. Missing credentials leave cleanup to the owner
    /// of the Cloudflare account. Storage errors still propagate.
    pub async fn execute(&self, trial: bool) -> Result<(), DomainError> {
        if trial {
            return Err(DomainError::TrialMode);
        }
        let _turn = self.lock.acquire().await;
        let Some(settings) = self.settings.load().await? else {
            return Ok(());
        };
        if let Some(token) = self.tokens.load_cloudflare_token().await?
            && let Some(tunnel) = self.tunnels.load().await?
        {
            self.remove_resources(&token, &tunnel, &settings).await
        } else {
            self.settings.clear().await
        }
    }

    async fn remove_resources(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        settings: &AppAddressSettings,
    ) -> Result<(), DomainError> {
        let wildcard = settings.scope.wildcard();
        let removed_ingress = if settings.created_ingress && settings.tunnel_id == tunnel.tunnel_id() {
            match self
                .api
                .remove_wildcard_ingress(token, tunnel, &wildcard, &settings.origin)
                .await
            {
                Ok(removed) => removed,
                Err(DomainError::NotFound(_)) => false,
                Err(error) => return Err(error),
            }
        } else {
            false
        };

        if let Err(error) = self.settings.clear().await {
            if removed_ingress {
                self.restore_ingress(token, tunnel, &wildcard, &settings.origin)
                    .await;
            }
            return Err(error);
        }

        // Delete DNS last so a failed local write never loses the original DNS record id.
        if let Some(id) = &settings.dns_record_id
            && let Err(error) = self.api.delete_record(token, &settings.zone_id, id).await
        {
            match self.settings.save(settings).await {
                Ok(()) if removed_ingress => {
                    self.restore_ingress(token, tunnel, &wildcard, &settings.origin)
                        .await
                }
                Ok(()) => {}
                Err(_) => tracing::error!("could not restore app address settings after DNS deletion failed"),
            }
            return Err(error);
        }
        Ok(())
    }

    async fn restore_ingress(&self, token: &ApiToken, tunnel: &TunnelToken, name: &str, origin: &str) {
        if self
            .api
            .ensure_wildcard_ingress(token, tunnel, name, origin)
            .await
            .is_err()
        {
            tracing::error!("could not restore wildcard ingress after disabling app addresses failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::app_address_tests::{CONFIRMED, disable, enable, published};
    use super::*;

    #[tokio::test]
    async fn disable_clears_settings_and_owned_dns_after_the_remote_tunnel_disappears() {
        let (w, chosen, _) = published("lar.example.com").await;
        enable(&w)
            .execute(&chosen, None, None, false, CONFIRMED)
            .await
            .unwrap();
        assert_eq!(w.api.record_names(), [chosen.as_str(), "*.example.com"]);
        w.api.ingress.lock().unwrap().clear();
        *w.api.missing_remote_tunnel.lock().unwrap() = true;

        disable(&w).execute(false).await.unwrap();

        assert_eq!(w.addresses.load().await.unwrap(), None);
        assert_eq!(w.api.record_names(), [chosen.as_str()]);
    }
}
