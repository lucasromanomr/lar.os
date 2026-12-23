//! Connects Cloudflare using the shared API credential.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    CloudflareCredential, CloudflareDisplayName, TunnelAccount, TunnelAdmin, TunnelStore, TunnelToken,
};
use lar_domain::system::AddressProbe;

pub use super::connect_discovery::TunnelCandidate;
use super::connect_discovery::{discover_accounts, discover_candidates};
use super::{SetTunnel, TunnelLock};

/// Administrator's choice after tunnel discovery.
#[derive(Debug)]
pub enum TunnelChoice {
    /// Attach a discovered remotely managed tunnel.
    Use(String),
    /// Create a new remotely managed tunnel.
    Create,
}

/// The optional inputs supplied to a connection attempt.
#[derive(Debug, Default)]
pub struct ConnectRequest {
    /// A replacement for the stored API credential.
    pub api_token: Option<ApiToken>,
    /// Account selected after discovery.
    pub account_id: Option<String>,
    /// Tunnel selected after discovery.
    pub choice: Option<TunnelChoice>,
}

/// The tunnel is ready, or the administrator must confirm a choice.
#[derive(Debug)]
pub enum ConnectOutcome {
    /// LarOS has a saved tunnel token.
    Connected,
    /// Choose one account from the active zones.
    ChooseAccount(Vec<TunnelAccount>),
    /// Choose a matching tunnel or request a new one.
    ChooseTunnel(Vec<TunnelCandidate>),
}

/// Discovers and attaches a tunnel without changing ingress or DNS.
#[derive(Clone)]
pub struct ConnectTunnel {
    credential: Arc<dyn CloudflareCredential>,
    store: Arc<dyn TunnelStore>,
    admin: Arc<dyn TunnelAdmin>,
    addresses: Arc<dyn AddressProbe>,
    set: SetTunnel,
    port: u16,
}

impl std::fmt::Debug for ConnectTunnel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectTunnel").finish_non_exhaustive()
    }
}

impl ConnectTunnel {
    /// Wires discovery and setup to the same tunnel lock and the LarOS HTTP port.
    pub fn new(
        credential: Arc<dyn CloudflareCredential>,
        store: Arc<dyn TunnelStore>,
        admin: Arc<dyn TunnelAdmin>,
        addresses: Arc<dyn AddressProbe>,
        set: SetTunnel,
        port: u16,
    ) -> Self {
        Self {
            credential,
            store,
            admin,
            addresses,
            set,
            port,
        }
    }

    /// Validates the current selection and either asks for a choice or connects.
    pub async fn execute(&self, request: ConnectRequest) -> Result<ConnectOutcome, DomainError> {
        let _turn = self.lock().acquire().await;
        self.execute_locked(request).await
    }

    pub(super) fn lock(&self) -> &TunnelLock {
        &self.set.lock
    }

    pub(super) async fn check_saved_tunnel(&self, token: &ApiToken) -> Result<bool, DomainError> {
        let Some(tunnel) = self.store.load().await? else {
            return Ok(false);
        };
        self.admin
            .check_tunnel(token, tunnel.account_id(), tunnel.tunnel_id())
            .await?;
        Ok(true)
    }

    pub(super) async fn execute_locked(
        &self,
        request: ConnectRequest,
    ) -> Result<ConnectOutcome, DomainError> {
        let replacement = request.api_token.as_ref();
        let stored;
        let token = match replacement {
            Some(token) => token,
            None => {
                stored = self.credential.token().await?.ok_or_else(missing_token)?;
                &stored
            }
        };
        if self.check_saved_tunnel(token).await? {
            self.save_credential(replacement).await?;
            return Ok(ConnectOutcome::Connected);
        }

        let discovery = discover_accounts(self.admin.as_ref(), token).await?;
        let Some(account) = discovery.select(request.account_id.as_deref())? else {
            self.save_credential(replacement).await?;
            return Ok(ConnectOutcome::ChooseAccount(discovery.accounts));
        };
        let zone = discovery
            .active_zone(self.admin.as_ref(), token, &account.id)
            .await?;
        self.admin.check_dns(token, &zone).await?;
        let candidates = discover_candidates(
            self.admin.as_ref(),
            self.addresses.as_ref(),
            token,
            &account.id,
            self.port,
        )
        .await?;
        self.connect_selected(token, replacement, account, request.choice, candidates)
            .await
    }

    async fn connect_selected(
        &self,
        token: &ApiToken,
        replacement: Option<&ApiToken>,
        account: &TunnelAccount,
        choice: Option<TunnelChoice>,
        candidates: Vec<TunnelCandidate>,
    ) -> Result<ConnectOutcome, DomainError> {
        let account_name = CloudflareDisplayName::new(&account.name);
        match choice {
            Some(TunnelChoice::Use(id)) => {
                let candidate = candidates
                    .iter()
                    .find(|candidate| candidate.tunnel.id == id)
                    .ok_or_else(|| {
                        DomainError::invalid(
                            "cloudflare_tunnel_not_candidate",
                            "the selected tunnel does not serve this LarOS listener",
                        )
                    })?;
                if candidate.tunnel.managed_locally {
                    return Err(DomainError::invalid(
                        "cloudflare_tunnel_local",
                        "the selected tunnel is managed locally",
                    ));
                }
                let tunnel = self.read_token(token, &account.id, &id).await?;
                self.save_credential(replacement).await?;
                self.set
                    .start_and_save(&tunnel, None, account_name.as_ref(), false)
                    .await?;
            }
            None if !candidates.is_empty() => {
                self.save_credential(replacement).await?;
                return Ok(ConnectOutcome::ChooseTunnel(candidates));
            }
            _ => {
                let hostname = self.addresses.hostname().await?;
                self.save_credential(replacement).await?;
                self.create(token, &account.id, &hostname, account_name.as_ref())
                    .await?;
            }
        }
        Ok(ConnectOutcome::Connected)
    }

    async fn save_credential(&self, replacement: Option<&ApiToken>) -> Result<(), DomainError> {
        if let Some(token) = replacement {
            self.credential.replace_key(token).await?;
        }
        Ok(())
    }

    async fn read_token(
        &self,
        token: &ApiToken,
        account: &str,
        id: &str,
    ) -> Result<TunnelToken, DomainError> {
        let tunnel = self.admin.connector_token(token, account, id).await?;
        if tunnel.tunnel_id() != id || tunnel.account_id() != account {
            return Err(DomainError::external(
                "cloudflare",
                "invalid connector token for the selected tunnel",
            ));
        }
        Ok(tunnel)
    }

    async fn create(
        &self,
        token: &ApiToken,
        account: &str,
        hostname: &str,
        account_name: Option<&CloudflareDisplayName>,
    ) -> Result<(), DomainError> {
        let id = self.create_with_available_name(token, account, hostname).await?;
        let result = match self.read_token(token, account, &id).await {
            Ok(tunnel) => self.set.start_and_save(&tunnel, None, account_name, true).await,
            Err(error) => {
                self.set.stop_uncommitted().await;
                Err(error)
            }
        };
        if result.is_err() {
            // The connector may have contacted Cloudflare even if setup failed.
            if self.admin.clean_connections(token, account, &id).await.is_err() {
                tracing::error!("could not clean up connections for a failed tunnel setup");
            }
            if self.admin.delete(token, account, &id).await.is_err() {
                tracing::error!("could not delete the tunnel after setup failed");
            }
        }
        result
    }

    async fn create_with_available_name(
        &self,
        token: &ApiToken,
        account: &str,
        hostname: &str,
    ) -> Result<String, DomainError> {
        let base = format!("LarOS {hostname}");
        // shortcut: ten attempts keep name conflicts from delaying setup indefinitely.
        for number in 1..=10 {
            let name = if number == 1 {
                base.clone()
            } else {
                format!("{base} {number}")
            };
            if let Some(id) = self.admin.create(token, account, &name).await? {
                return Ok(id);
            }
        }
        Err(DomainError::conflict(
            "cloudflare_tunnel_name_taken",
            "no available name for the new Cloudflare tunnel",
        ))
    }
}

pub(super) fn missing_token() -> DomainError {
    DomainError::invalid("cloudflare_token_missing", "save a Cloudflare API token first")
}
