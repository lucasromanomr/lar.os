//! Use case: opt in to automatic app addresses on a published LarOS name.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    AppAddressSettings, AppAddressStore, NewPublication, PublicationStore, TunnelConnector, TunnelToken,
};
use lar_domain::gateway::{Hostname, RouteRepository};

use super::app_address_adoption::{AdoptAppAddress, AdoptionProgress};
use super::plan_app_address_activation::{ActivationPlan, prepare, use_chosen_name};
use super::publish_name::{NameIngress, NameProgress, PublishName};
use super::{AppAddressTunnel, TunnelLock, publish::credentials};

/// Explicit consent to expose apps and, separately, to adopt a hand-made route.
#[derive(Debug, Clone, Copy)]
pub struct AppAddressConsent {
    /// Enabled addresses become reachable from the internet behind LarOS sign-in.
    pub expose_apps: bool,
    /// Activation may replace the origin service of the selected dashboard rule.
    pub change_ingress: bool,
    /// May publish the name when it has no publication or ingress rule.
    pub create_name: bool,
    /// Give eligible apps addresses automatically, honoring any saved per-app choices.
    pub auto_new_apps: bool,
}

/// Enables the wildcard and records who owns each remote resource.
#[derive(Clone)]
pub struct EnableAppAddresses {
    adopt: AdoptAppAddress,
    settings: Arc<dyn AppAddressStore>,
    routes: Arc<dyn RouteRepository>,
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
        routes: Arc<dyn RouteRepository>,
        lock: TunnelLock,
    ) -> Self {
        Self {
            adopt: AdoptAppAddress {
                remote,
                connector,
                publications,
            },
            settings,
            routes,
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
                "confirm that enabled app addresses will be reachable from the internet",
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
        if self
            .routes
            .list()
            .await?
            .iter()
            .any(|route| &route.hostname == chosen)
        {
            return Err(DomainError::conflict(
                "app_addresses_name_route_taken",
                "choose a name without a LarOS gateway route or change the route's name",
            )
            .with("host", chosen));
        }
        let plan = prepare(&self.adopt, &token, &tunnel, chosen, request_host, consent).await?;
        self.activate(&token, &tunnel, plan).await
    }

    async fn activate(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        plan: ActivationPlan,
    ) -> Result<(), DomainError> {
        let mut settings = plan.settings;
        let scope = settings.scope.clone();
        let zone_id = settings.zone_id.clone();
        let origin = settings.origin.clone();
        let publish = plan.create.as_ref().map(|(edit, create_dns)| {
            (
                PublishName {
                    api: &*self.adopt.remote.api,
                    publications: &*self.adopt.publications,
                    token,
                    tunnel,
                    host: scope.laros_name(),
                    zone: &zone_id,
                    origin: &origin,
                    ingress: NameIngress::Create(edit),
                },
                *create_dns,
            )
        });
        let mut name_progress = NameProgress::default();
        let mut adoption_progress = AdoptionProgress::default();
        let publication = if let Some((publish, create_dns)) = &publish {
            publish
                .apply(*create_dns, None, &mut name_progress)
                .await
                .map(drop)
        } else if let Some(snapshot) = plan.adoption {
            let publication = NewPublication {
                hostname: settings.scope.laros_name().clone(),
                zone_id: settings.zone_id.clone(),
                dns_record_id: None,
                route_id: None,
                created_route: false,
            };
            self.adopt
                .apply(token, tunnel, publication, snapshot, &mut adoption_progress)
                .await
        } else {
            Ok(())
        };
        let result = match publication {
            Ok(()) => {
                self.apply(token, tunnel, &mut settings, plan.create_wildcard_dns)
                    .await
            }
            Err(error) => Err(error),
        };
        if result.is_err() {
            self.roll_back(token, tunnel, &settings).await;
            self.adopt.roll_back(token, tunnel, adoption_progress).await;
            if let Some((publish, _)) = publish {
                publish.roll_back(name_progress).await;
            }
        }
        result
    }

    async fn apply(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        settings: &mut AppAddressSettings,
        create_dns: bool,
    ) -> Result<(), DomainError> {
        let wildcard = settings.scope.wildcard();
        let api = &self.adopt.remote.api;
        if create_dns {
            settings.dns_record_id = Some(
                api.create_setup_cname(token, &settings.zone_id, &wildcard, &tunnel.cname_target())
                    .await?,
            );
        }
        settings.created_ingress = api
            .ensure_wildcard_ingress(token, tunnel, &wildcard, &settings.origin)
            .await?;
        self.settings.activate(settings).await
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
