//! Account selection and tunnel discovery for a connection attempt.

use std::collections::HashSet;

use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{AccountTunnel, AccountZone, TunnelAccount, TunnelAdmin, reaches_laros};
use lar_domain::system::AddressProbe;

/// A tunnel with at least one ingress rule that reaches this LarOS listener.
#[derive(Debug)]
pub struct TunnelCandidate {
    /// Tunnel identity, management and connector status.
    pub tunnel: AccountTunnel,
    /// Ingress hostnames that point to this server.
    pub hostnames: Vec<String>,
}

pub(super) struct Discovery {
    pub accounts: Vec<TunnelAccount>,
    active: Vec<AccountZone>,
    accounts_from_zones: bool,
}

impl Discovery {
    pub fn select(&self, requested: Option<&str>) -> Result<Option<&TunnelAccount>, DomainError> {
        if let Some(id) = requested {
            let account = self
                .accounts
                .iter()
                .find(|account| account.id == id)
                .ok_or_else(|| {
                    DomainError::invalid(
                        "cloudflare_account_unknown",
                        "the Cloudflare account is not available",
                    )
                })?;
            return Ok(Some(account));
        }
        match self.accounts.as_slice() {
            [account] => Ok(Some(account)),
            _ => Ok(None),
        }
    }

    pub async fn active_zone(
        &self,
        admin: &dyn TunnelAdmin,
        token: &ApiToken,
        account: &str,
    ) -> Result<String, DomainError> {
        if self.accounts_from_zones {
            return self
                .active
                .iter()
                .find(|zone| zone.account.as_ref().is_some_and(|a| a.id == account))
                .map(|zone| zone.id.clone())
                .ok_or_else(no_active_zone);
        }
        // The global response omitted zone ownership. Ask for zones scoped to
        // this account before using one to check DNS access.
        admin
            .zones(token, Some(account))
            .await?
            .into_iter()
            .find(|zone| zone.active && zone.account.as_ref().is_none_or(|a| a.id == account))
            .map(|zone| zone.id)
            .ok_or_else(no_active_zone)
    }
}

pub(super) async fn discover_accounts(
    admin: &dyn TunnelAdmin,
    token: &ApiToken,
) -> Result<Discovery, DomainError> {
    let active: Vec<_> = admin
        .zones(token, None)
        .await?
        .into_iter()
        .filter(|zone| zone.active)
        .collect();
    if active.is_empty() {
        return Err(no_active_zone());
    }
    let mut seen = HashSet::new();
    let mut accounts: Vec<_> = active
        .iter()
        .filter_map(|zone| zone.account.as_ref())
        .filter(|account| seen.insert(account.id.clone()))
        .cloned()
        .collect();
    let accounts_from_zones = !accounts.is_empty();
    if !accounts_from_zones {
        accounts = admin.accounts(token).await?;
        accounts.retain(|account| seen.insert(account.id.clone()));
    }
    if accounts.is_empty() {
        return Err(DomainError::invalid(
            "cloudflare_no_account",
            "no Cloudflare account is available",
        ));
    }
    Ok(Discovery {
        accounts,
        active,
        accounts_from_zones,
    })
}

fn no_active_zone() -> DomainError {
    DomainError::invalid(
        "cloudflare_no_active_zone",
        "no active Cloudflare zone is available",
    )
}

pub(super) async fn discover_candidates(
    admin: &dyn TunnelAdmin,
    addresses: &dyn AddressProbe,
    token: &ApiToken,
    account: &str,
    port: u16,
) -> Result<Vec<TunnelCandidate>, DomainError> {
    let tunnels = admin.tunnels(token, account).await?;
    if tunnels.is_empty() {
        return Ok(Vec::new());
    }
    let ips = addresses.interface_ips().await?;
    let mut candidates = Vec::new();
    for tunnel in tunnels {
        let mut hostnames: Vec<_> = admin
            .ingress(token, account, &tunnel.id)
            .await?
            .into_iter()
            .filter(|(hostname, service)| !hostname.trim().is_empty() && reaches_laros(service, port, &ips))
            .map(|(hostname, _)| hostname)
            .collect();
        hostnames.sort_unstable();
        hostnames.dedup();
        if !hostnames.is_empty() {
            candidates.push(TunnelCandidate { tunnel, hostnames });
        }
    }
    Ok(candidates)
}
