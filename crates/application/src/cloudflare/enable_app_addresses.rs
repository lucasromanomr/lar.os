//! Use case: opt in to automatic app addresses on a published LarOS name.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    AppAddressSettings, AppAddressStore, NewPublication, PublicationStore, TunnelConnector, TunnelToken,
};
use lar_domain::gateway::Hostname;

use super::app_address_adoption::{AdoptAppAddress, AdoptionProgress};
use super::plan_app_address_activation::{ActivationPlan, prepare, use_chosen_name};
use super::{AppAddressTunnel, TunnelLock, publish::credentials};

/// Explicit consent to expose apps and, separately, to adopt a hand-made route.
#[derive(Debug, Clone, Copy)]
pub struct AppAddressConsent {
    /// Installed apps become reachable from the internet behind LarOS sign-in.
    pub expose_apps: bool,
    /// Activation may replace the origin service of the selected dashboard rule.
    pub change_ingress: bool,
}

/// Enables the wildcard and records who owns each remote resource.
#[derive(Clone)]
pub struct EnableAppAddresses {
    adopt: AdoptAppAddress,
    settings: Arc<dyn AppAddressStore>,
    lock: TunnelLock,
}

impl std::fmt::Debug for EnableAppAddresses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnableAppAddresses").finish_non_exhaustive()
    }
}

impl EnableAppAddresses {
    /// Shares the same lock and origin as publishing a name.
    pub fn new(
        remote: AppAddressTunnel,
        connector: Arc<dyn TunnelConnector>,
        publications: Arc<dyn PublicationStore>,
        settings: Arc<dyn AppAddressStore>,
        lock: TunnelLock,
    ) -> Self {
        Self {
            adopt: AdoptAppAddress {
                remote,
                connector,
                publications,
            },
            settings,
            lock,
        }
    }

    /// The trusted tunnel name must match the chosen name.
    /// The separate request Host hint can only refuse activation, including
    /// when a hand-made origin sends the request over the LAN.
    pub async fn execute(
        &self,
        chosen: &Hostname,
        tunnel_request_host: Option<&Hostname>,
        request_host: Option<&Hostname>,
        trial: bool,
        consent: AppAddressConsent,
    ) -> Result<(), DomainError> {
        if trial {
            return Err(DomainError::TrialMode);
        }
        if !consent.expose_apps {
            return Err(DomainError::invalid(
                "app_addresses_confirmation_required",
                "confirm that installed apps will be reachable from the internet",
            ));
        }
        if let Some(host) = tunnel_request_host.filter(|host| *host != chosen) {
            return Err(use_chosen_name(host, chosen));
        }
        let _turn = self.lock.acquire().await;
        let remote = &self.adopt.remote;
        let (token, tunnel) = credentials(&*remote.tokens, &*remote.tunnels).await?;
        if let Some(current) = self.settings.load().await? {
            if current.scope.laros_name() == chosen && current.tunnel_id == tunnel.tunnel_id() {
                return Ok(());
            }
            return Err(DomainError::conflict(
                "app_addresses_already_enabled",
                "turn off app addresses before choosing another name or tunnel",
            ));
        }
        let ActivationPlan {
            mut settings,
            adoption,
        } = prepare(
            &self.adopt,
            &token,
            &tunnel,
            chosen,
            request_host,
            consent.change_ingress,
        )
        .await?;
        let mut progress = AdoptionProgress::default();
        let result = self
            .activate(&token, &tunnel, &mut settings, adoption, &mut progress)
            .await;
        if result.is_err() {
            self.roll_back(&token, &tunnel, &settings).await;
            self.adopt.roll_back(&token, &tunnel, progress).await;
        }
        result
    }

    async fn activate(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        settings: &mut AppAddressSettings,
        adoption: Option<lar_domain::cloudflare::IngressSnapshot>,
        progress: &mut AdoptionProgress,
    ) -> Result<(), DomainError> {
        if let Some(snapshot) = adoption {
            let publication = NewPublication {
                hostname: settings.scope.laros_name().clone(),
                zone_id: settings.zone_id.clone(),
                dns_record_id: None,
                route_id: None,
                created_route: false,
            };
            self.adopt
                .apply(token, tunnel, publication, snapshot, progress)
                .await?;
        }
        self.apply(token, tunnel, settings).await
    }

    async fn apply(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        settings: &mut AppAddressSettings,
    ) -> Result<(), DomainError> {
        let wildcard = settings.scope.wildcard();
        let zone = &settings.zone_id;
        let target = tunnel.cname_target();
        match self.adopt.remote.api.find_record(token, zone, &wildcard).await? {
            Some(record) if record.is_proxied_cname_to(&target) => {}
            Some(_) => {
                return Err(DomainError::conflict(
                    "app_addresses_dns_conflict",
                    "the existing wildcard DNS record is not a proxied CNAME to this tunnel",
                )
                .with("host", &wildcard));
            }
            None => {
                settings.dns_record_id = Some(
                    self.adopt
                        .remote
                        .api
                        .create_cname(token, zone, &wildcard, &target)
                        .await?,
                );
            }
        }
        settings.created_ingress = self
            .adopt
            .remote
            .api
            .ensure_wildcard_ingress(token, tunnel, &wildcard, &settings.origin)
            .await?;
        self.settings.save(settings).await
    }

    async fn roll_back(&self, token: &ApiToken, tunnel: &TunnelToken, settings: &AppAddressSettings) {
        if settings.created_ingress
            && self
                .adopt
                .remote
                .api
                .remove_wildcard_ingress(token, tunnel, &settings.scope.wildcard(), &settings.origin)
                .await
                .is_err()
        {
            tracing::error!("could not undo wildcard ingress creation");
        }
        if let Some(record) = &settings.dns_record_id
            && self
                .adopt
                .remote
                .api
                .delete_record(token, &settings.zone_id, record)
                .await
                .is_err()
        {
            tracing::error!("could not undo wildcard DNS creation");
        }
    }
}
