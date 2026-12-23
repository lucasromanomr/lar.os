//! Use case: publish a host name through the tunnel.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    CloudflareCredential, Publication, PublicationStore, TunnelApi, TunnelStore, TunnelToken, zone_for,
};
use lar_domain::gateway::{Hostname, NewRoute, RouteId, RouteRepository};

use super::TunnelLock;
use super::publish_name::{NameIngress, NameProgress, PublishName};

/// What to publish: a public host name, and optionally the gateway route
/// (app) it should reach. Without a route the name reaches whatever the
/// gateway serves for it, which is Lar's own interface unless a route claims it.
#[derive(Debug, Clone)]
pub struct PublishRequest {
    pub hostname: Hostname,
    pub route_id: Option<RouteId>,
}

/// Use case: make `hostname` answer from the internet through the tunnel.
///
/// Steps, each undone if a later one fails: a gateway route for the name
/// (when the chosen app answers on another name), a proxied `CNAME` to
/// `<tunnel>.cfargotunnel.com` (reused when it already points there), an
/// ingress rule sending the name to Lar, and the stored publication.
#[derive(Clone)]
pub struct Publish {
    api: Arc<dyn TunnelApi>,
    tokens: Arc<dyn CloudflareCredential>,
    tunnels: Arc<dyn TunnelStore>,
    publications: Arc<dyn PublicationStore>,
    routes: Arc<dyn RouteRepository>,
    origin: String,
    lock: TunnelLock,
}

impl std::fmt::Debug for Publish {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Publish").finish_non_exhaustive()
    }
}

impl Publish {
    /// `origin` is where `cloudflared` (host network) reaches Lar's gateway,
    /// e.g. `http://127.0.0.1:3000`.
    pub fn new(
        api: Arc<dyn TunnelApi>,
        tokens: Arc<dyn CloudflareCredential>,
        tunnels: Arc<dyn TunnelStore>,
        publications: Arc<dyn PublicationStore>,
        routes: Arc<dyn RouteRepository>,
        origin: String,
        lock: TunnelLock,
    ) -> Self {
        Self {
            api,
            tokens,
            tunnels,
            publications,
            routes,
            origin,
            lock,
        }
    }

    pub async fn execute(&self, request: PublishRequest) -> Result<Publication, DomainError> {
        let _turn = self.lock.acquire().await;
        self.publish(request).await.map_err(legacy_error)
    }

    async fn publish(&self, request: PublishRequest) -> Result<Publication, DomainError> {
        let (token, tunnel) = credentials(&*self.tokens, &*self.tunnels).await?;
        let host = request.hostname;
        if self.publications.list().await?.iter().any(|p| p.hostname == host) {
            return Err(DomainError::Conflict(format!("{host} is already published")));
        }
        let zones = self.api.zones(&token).await?;
        let zone = zone_for(host.as_str(), &zones)
            .ok_or_else(|| {
                DomainError::Invalid(format!(
                    "{host} is in none of the Cloudflare zones this token can see"
                ))
            })?
            .clone();

        let route = if let Some(id) = request.route_id {
            Some(self.route_for(id, &host).await?)
        } else {
            None
        };
        let name = PublishName {
            api: &*self.api,
            publications: &*self.publications,
            token: &token,
            tunnel: &tunnel,
            host: &host,
            zone: &zone.id,
            origin: &self.origin,
            ingress: NameIngress::Replace,
        };
        let mut progress = NameProgress::default();
        let result = match self.needs_dns(&token, &tunnel, &host, &zone.id).await {
            Ok(create_dns) => name.apply(create_dns, route, &mut progress).await,
            Err(error) => Err(error),
        };
        if result.is_err() {
            name.roll_back(progress).await;
            if let Some((id, true)) = route {
                let _ = self.routes.delete(id).await;
            }
        }
        result
    }

    async fn needs_dns(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        host: &Hostname,
        zone_id: &str,
    ) -> Result<bool, DomainError> {
        let target = tunnel.cname_target();
        match self.api.find_record(token, zone_id, host.as_str()).await? {
            Some(r) if r.kind == "CNAME" && r.content.eq_ignore_ascii_case(&target) => Ok(false),
            Some(r) => Err(DomainError::Conflict(format!(
                "{host} already has a {} record in Cloudflare; remove it there or pick another name",
                r.kind
            ))),
            None => Ok(true),
        }
    }

    /// The route to use for `host`: the chosen one when it already answers on
    /// `host`, otherwise a new route on `host` to the same app. The flag says
    /// whether it was created here.
    async fn route_for(&self, id: RouteId, host: &Hostname) -> Result<(RouteId, bool), DomainError> {
        let route = self
            .routes
            .list()
            .await?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or_else(|| DomainError::NotFound(format!("route {id}")))?;
        if &route.hostname == host {
            return Ok((id, false));
        }
        let created = self
            .routes
            .insert(NewRoute {
                hostname: host.clone(),
                target: route.target,
                gate: route.gate,
                app_id: route.app_id,
            })
            .await?;
        Ok((created.id, true))
    }
}

fn legacy_error(error: DomainError) -> DomainError {
    match error.code() {
        Some("cloudflare_token_permission") => DomainError::Invalid(error.to_string()),
        Some("cloudflare_unreachable") => DomainError::external("cloudflare", error),
        _ => error,
    }
}

/// The saved API token and tunnel, or `Invalid` saying which one is missing.
pub(super) async fn credentials(
    tokens: &dyn CloudflareCredential,
    tunnels: &dyn TunnelStore,
) -> Result<(ApiToken, TunnelToken), DomainError> {
    let token = tokens
        .token()
        .await?
        .ok_or_else(|| DomainError::Invalid("save a Cloudflare API token first".into()))?;
    let tunnel = tunnels
        .load()
        .await?
        .ok_or_else(|| DomainError::Invalid("connect a Cloudflare tunnel first".into()))?;
    Ok((token, tunnel))
}

#[cfg(test)]
#[path = "publish_tests.rs"]
pub(crate) mod tests;
