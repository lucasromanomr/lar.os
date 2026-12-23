//! Use case: opt in to automatic app addresses on a published LarOS name.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::{AcmeSettingsStore, ApiToken};
use lar_domain::cloudflare::{
    AppAddressScope, AppAddressSettings, AppAddressStore, PublicationStore, TunnelApi, TunnelStore,
    TunnelToken, unpublished_origin_names,
};
use lar_domain::gateway::Hostname;

use super::{TunnelLock, publish::credentials};

/// Enables the wildcard and records who owns each remote resource.
#[derive(Clone)]
pub struct EnableAppAddresses {
    api: Arc<dyn TunnelApi>,
    tokens: Arc<dyn AcmeSettingsStore>,
    tunnels: Arc<dyn TunnelStore>,
    publications: Arc<dyn PublicationStore>,
    settings: Arc<dyn AppAddressStore>,
    lock: TunnelLock,
    origin: String,
}

impl std::fmt::Debug for EnableAppAddresses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnableAppAddresses").finish_non_exhaustive()
    }
}

impl EnableAppAddresses {
    /// Shares the same lock and origin as publishing a name.
    pub fn new(
        api: Arc<dyn TunnelApi>,
        tokens: Arc<dyn AcmeSettingsStore>,
        tunnels: Arc<dyn TunnelStore>,
        publications: Arc<dyn PublicationStore>,
        settings: Arc<dyn AppAddressStore>,
        lock: TunnelLock,
        origin: String,
    ) -> Self {
        Self {
            api,
            tokens,
            tunnels,
            publications,
            settings,
            lock,
            origin,
        }
    }

    /// `tunnel_request_host` is populated only from a trusted tunnel request.
    /// A caller arriving through the tunnel must use the chosen LarOS name.
    pub async fn execute(
        &self,
        chosen: &Hostname,
        tunnel_request_host: Option<&Hostname>,
        trial: bool,
    ) -> Result<(), DomainError> {
        if trial {
            return Err(DomainError::TrialMode);
        }
        if let Some(host) = tunnel_request_host.filter(|host| *host != chosen) {
            return Err(DomainError::conflict(
                "app_addresses_use_chosen_name",
                "open the chosen LarOS name before enabling app addresses through the tunnel",
            )
            .with("host", host)
            .with("chosen", chosen));
        }
        let _turn = self.lock.acquire().await;
        let (token, tunnel) = credentials(&*self.tokens, &*self.tunnels).await?;
        if let Some(current) = self.settings.load().await? {
            if current.scope.laros_name() == chosen && current.tunnel_id == tunnel.tunnel_id() {
                return Ok(());
            }
            return Err(DomainError::conflict(
                "app_addresses_already_enabled",
                "turn off app addresses before choosing another name or tunnel",
            ));
        }
        let mut settings = self.prepare(chosen, &token, &tunnel).await?;
        let result = self.apply(&token, &tunnel, &mut settings).await;
        if result.is_err() {
            self.roll_back(&token, &tunnel, &settings).await;
        }
        result
    }

    async fn prepare(
        &self,
        chosen: &Hostname,
        token: &ApiToken,
        tunnel: &TunnelToken,
    ) -> Result<AppAddressSettings, DomainError> {
        let publications = self.publications.list().await?;
        let publication = publications
            .iter()
            .find(|p| &p.hostname == chosen && p.route_id.is_none())
            .ok_or_else(|| {
                DomainError::invalid(
                    "app_addresses_name_not_published",
                    "choose a published LarOS name",
                )
            })?;
        let zone = self
            .api
            .zones(token)
            .await?
            .into_iter()
            .find(|z| z.id == publication.zone_id)
            .ok_or_else(|| {
                DomainError::invalid(
                    "app_addresses_zone_unavailable",
                    "the Cloudflare token cannot access the published name's zone",
                )
            })?;
        let scope = AppAddressScope::new(chosen.clone(), Hostname::parse(&zone.name)?)?;
        let rules = self.api.ingress(token, tunnel).await?;
        let names = unpublished_origin_names(&scope, &rules, &publications, &self.origin);
        if !names.is_empty() {
            let hosts = names.iter().map(String::as_str).collect::<Vec<_>>().join(", ");
            return Err(DomainError::conflict(
                "app_addresses_unpublished_ingress",
                "publish the existing LarOS names in this zone before enabling app addresses",
            )
            .with("hosts", hosts));
        }
        Ok(AppAddressSettings {
            scope,
            zone_id: zone.id,
            tunnel_id: tunnel.tunnel_id().to_owned(),
            origin: self.origin.clone(),
            dns_record_id: None,
            created_ingress: false,
        })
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
        match self.api.find_record(token, zone, &wildcard).await? {
            Some(record)
                if record.kind == "CNAME"
                    && record.proxied
                    && record.content.trim_end_matches('.').eq_ignore_ascii_case(&target) => {}
            Some(_) => {
                return Err(DomainError::conflict(
                    "app_addresses_dns_conflict",
                    "the existing wildcard DNS record is not a proxied CNAME to this tunnel",
                )
                .with("host", &wildcard));
            }
            None => {
                settings.dns_record_id = Some(self.api.create_cname(token, zone, &wildcard, &target).await?);
            }
        }
        settings.created_ingress = self
            .api
            .ensure_wildcard_ingress(token, tunnel, &wildcard, &settings.origin)
            .await?;
        self.settings.save(settings).await
    }

    async fn roll_back(&self, token: &ApiToken, tunnel: &TunnelToken, settings: &AppAddressSettings) {
        if settings.created_ingress
            && self
                .api
                .remove_wildcard_ingress(token, tunnel, &settings.scope.wildcard(), &settings.origin)
                .await
                .is_err()
        {
            tracing::error!("could not undo wildcard ingress creation");
        }
        if let Some(record) = &settings.dns_record_id
            && self
                .api
                .delete_record(token, &settings.zone_id, record)
                .await
                .is_err()
        {
            tracing::error!("could not undo wildcard DNS creation");
        }
    }
}
