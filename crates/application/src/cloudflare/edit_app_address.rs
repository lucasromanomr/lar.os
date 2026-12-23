//! Validate a custom name locally and remotely before a transaction rechecks and saves it.

use std::{fmt, sync::Arc};

use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::cloudflare::{AppAddressChange, AppAddressNames, AppAddressSettings, names_host};
use lar_domain::gateway::Hostname;

use super::AppAddressTunnel;

/// Changes per-app wildcard preferences without modifying Cloudflare.
#[derive(Clone)]
pub struct EditAppAddress {
    pub(super) remote: AppAddressTunnel,
    pub(super) names: Arc<dyn AppAddressNames>,
}

impl fmt::Debug for EditAppAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EditAppAddress").finish_non_exhaustive()
    }
}

impl EditAppAddress {
    /// Shares the same snapshot and port as the gateway.
    pub fn new(remote: AppAddressTunnel, names: Arc<dyn AppAddressNames>) -> Self {
        Self { remote, names }
    }

    /// Applies a preference, contacting Cloudflare only for a new custom name.
    pub async fn execute(&self, app: &AppId, change: AppAddressChange) -> Result<(), DomainError> {
        let expected = if matches!(change, AppAddressChange::Label(Some(_))) {
            Some(self.check_custom(app, &change).await?.0)
        } else {
            None
        };
        self.names
            .change(app, &change, expected.as_ref(), self.remote.http_port())
            .await
    }

    pub(super) async fn check_custom(
        &self,
        app: &AppId,
        change: &AppAddressChange,
    ) -> Result<(AppAddressSettings, Hostname), DomainError> {
        let local = self.names.snapshot().await?;
        let host = local
            .validate(app, change, self.remote.http_port())?
            .ok_or_else(cannot_check)?;
        let settings = local.settings.ok_or_else(scope_changed)?;
        self.check_remote(&host, &settings).await?;
        Ok((settings, host))
    }

    async fn check_remote(&self, host: &Hostname, settings: &AppAddressSettings) -> Result<(), DomainError> {
        let token = self
            .remote
            .tokens
            .token()
            .await
            .map_err(|_| cannot_check())?
            .ok_or_else(cannot_check)?;
        let tunnel = self
            .remote
            .tunnels
            .load()
            .await
            .map_err(|_| cannot_check())?
            .filter(|tunnel| tunnel.tunnel_id() == settings.tunnel_id)
            .ok_or_else(cannot_check)?;
        let records = self
            .remote
            .api
            .records_at(&token, &settings.zone_id, host.as_str())
            .await
            .map_err(|_| cannot_check())?;
        if !records.is_empty() {
            return Err(DomainError::conflict(
                "app_address_dns_taken",
                "this address already has a DNS record",
            ));
        }
        let rules = self
            .remote
            .api
            .ingress(&token, &tunnel)
            .await
            .map_err(|_| cannot_check())?;
        if rules.iter().any(|rule| names_host(rule, host)) {
            return Err(DomainError::conflict(
                "app_address_tunnel_taken",
                "this address already has a tunnel rule",
            ));
        }
        Ok(())
    }
}

fn cannot_check() -> DomainError {
    DomainError::conflict(
        "app_address_cannot_check",
        "could not check this address with Cloudflare",
    )
}

pub(super) fn scope_changed() -> DomainError {
    DomainError::conflict(
        "app_address_scope_changed",
        "the app addresses changed, try again",
    )
}
