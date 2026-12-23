//! Use case: publish a host name through the tunnel.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::{AcmeSettingsStore, ApiToken};
use lar_domain::cloudflare::{
    NewPublication, Publication, PublicationStore, TunnelApi, TunnelStore, TunnelToken, zone_for,
};
use lar_domain::gateway::{Hostname, NewRoute, RouteId, RouteRepository};

use super::TunnelLock;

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
    tokens: Arc<dyn AcmeSettingsStore>,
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

/// Something already done that a failure must take back.
enum Undo {
    Route(RouteId),
    Record { zone_id: String, record_id: String },
    Ingress,
}

impl Publish {
    /// `origin` is where `cloudflared` (host network) reaches Lar's gateway,
    /// e.g. `http://127.0.0.1:3000`.
    pub fn new(
        api: Arc<dyn TunnelApi>,
        tokens: Arc<dyn AcmeSettingsStore>,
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

        let mut undo = Vec::new();
        let result = self
            .steps(&token, &tunnel, &host, &zone.id, request.route_id, &mut undo)
            .await;
        if result.is_err() {
            self.roll_back(&token, &tunnel, &host, undo).await;
        }
        result
    }

    async fn steps(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        host: &Hostname,
        zone_id: &str,
        route_id: Option<RouteId>,
        undo: &mut Vec<Undo>,
    ) -> Result<Publication, DomainError> {
        let (route_id, created_route) = match route_id {
            None => (None, false),
            Some(id) => {
                let (id, created) = self.route_for(id, host).await?;
                if created {
                    undo.push(Undo::Route(id));
                }
                (Some(id), created)
            }
        };

        let target = tunnel.cname_target();
        let dns_record_id = match self.api.find_record(token, zone_id, host.as_str()).await? {
            Some(r) if r.kind == "CNAME" && r.content.eq_ignore_ascii_case(&target) => None,
            Some(r) => {
                return Err(DomainError::Conflict(format!(
                    "{host} already has a {} record in Cloudflare; remove it there or pick another name",
                    r.kind
                )));
            }
            None => {
                let id = self
                    .api
                    .create_cname(token, zone_id, host.as_str(), &target)
                    .await?;
                undo.push(Undo::Record {
                    zone_id: zone_id.to_owned(),
                    record_id: id.clone(),
                });
                Some(id)
            }
        };

        self.api
            .add_ingress(token, tunnel, host.as_str(), &self.origin)
            .await?;
        undo.push(Undo::Ingress);

        self.publications
            .insert(NewPublication {
                hostname: host.clone(),
                zone_id: zone_id.to_owned(),
                dns_record_id,
                route_id,
                created_route,
            })
            .await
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

    /// Best effort, newest first: a failure here must not hide the error that
    /// caused the roll back.
    async fn roll_back(&self, token: &ApiToken, tunnel: &TunnelToken, host: &Hostname, undo: Vec<Undo>) {
        for step in undo.into_iter().rev() {
            let _ = match step {
                Undo::Ingress => self.api.remove_ingress(token, tunnel, host.as_str()).await,
                Undo::Record { zone_id, record_id } => {
                    self.api.delete_record(token, &zone_id, &record_id).await
                }
                Undo::Route(id) => self.routes.delete(id).await,
            };
        }
    }
}

/// The saved API token and tunnel, or `Invalid` saying which one is missing.
pub(super) async fn credentials(
    tokens: &dyn AcmeSettingsStore,
    tunnels: &dyn TunnelStore,
) -> Result<(ApiToken, TunnelToken), DomainError> {
    let token = tokens
        .load_cloudflare_token()
        .await?
        .ok_or_else(|| DomainError::Invalid("save a Cloudflare API token first".into()))?;
    let tunnel = tunnels
        .load()
        .await?
        .ok_or_else(|| DomainError::Invalid("connect a Cloudflare tunnel first".into()))?;
    Ok((token, tunnel))
}

#[cfg(test)]
pub(crate) mod tests {
    use lar_domain::cloudflare::DnsRecord;
    use lar_domain::gateway::{NewRoute, Upstream};

    use super::super::fake::{
        FakeApi, FakeConnector, FakePublications, FakeStore, FakeTokens, ID, LocalNetwork, token,
    };
    use super::*;
    use crate::gateway::fake::FakeRoutes;

    pub(crate) struct World {
        pub api: Arc<FakeApi>,
        pub tokens: Arc<FakeTokens>,
        pub tunnels: Arc<FakeStore>,
        pub connector: Arc<FakeConnector>,
        pub publications: Arc<FakePublications>,
        pub routes: Arc<FakeRoutes>,
        pub addresses: Arc<super::super::fake::FakeAddressStore>,
        pub lock: TunnelLock,
    }

    pub(crate) fn world() -> World {
        let tunnels = FakeStore::default();
        *tunnels.0.lock().unwrap() = Some(token());
        World {
            api: Arc::default(),
            tokens: Arc::new(FakeTokens::with_token()),
            tunnels: Arc::new(tunnels),
            connector: Arc::default(),
            publications: Arc::default(),
            routes: Arc::default(),
            addresses: Arc::default(),
            lock: TunnelLock::default(),
        }
    }

    impl World {
        pub fn app_address_tunnel(&self, port: u16) -> super::super::AppAddressTunnel {
            super::super::AppAddressTunnel::new(
                self.api.clone(),
                self.tokens.clone(),
                self.tunnels.clone(),
                Arc::new(LocalNetwork),
                ([0, 0, 0, 0], port).into(),
            )
        }

        pub fn publish(&self) -> Publish {
            Publish::new(
                self.api.clone(),
                self.tokens.clone(),
                self.tunnels.clone(),
                self.publications.clone(),
                self.routes.clone(),
                "http://127.0.0.1:3000".into(),
                self.lock.clone(),
            )
        }
    }

    pub(crate) fn host(name: &str) -> Hostname {
        Hostname::parse(name).unwrap()
    }

    fn request(name: &str, route_id: Option<RouteId>) -> PublishRequest {
        PublishRequest {
            hostname: host(name),
            route_id,
        }
    }

    #[tokio::test]
    async fn publishes_lar_itself() {
        let w = world();
        let p = w
            .publish()
            .execute(request("lar.example.com", None))
            .await
            .unwrap();
        assert_eq!(
            (p.zone_id.as_str(), p.dns_record_id.as_deref(), p.route_id),
            ("z1", Some("r1"), None)
        );
        let target = format!("{ID}.cfargotunnel.com");
        assert_eq!(w.api.records.lock().unwrap()[0].1.content, target);
        assert_eq!(
            *w.api.ingress.lock().unwrap(),
            vec![("lar.example.com".to_owned(), "http://127.0.0.1:3000".to_owned())]
        );
        let again = w.publish().execute(request("lar.example.com", None)).await;
        assert!(matches!(again, Err(DomainError::Conflict(_))));
    }

    #[tokio::test]
    async fn an_app_on_another_name_gets_its_own_route() {
        let w = world();
        let app = w
            .routes
            .insert(NewRoute {
                hostname: host("photos.lar.local"),
                target: Upstream::parse("http://127.0.0.1:2283").unwrap(),
                gate: true,
                app_id: Some("immich".into()),
            })
            .await
            .unwrap();
        let p = w
            .publish()
            .execute(request("photos.example.com", Some(app.id)))
            .await
            .unwrap();
        assert!(p.created_route);
        let created = w
            .routes
            .all()
            .into_iter()
            .find(|r| Some(r.id) == p.route_id)
            .unwrap();
        assert_eq!(
            (created.hostname.as_str(), created.gate, created.app_id.as_deref()),
            ("photos.example.com", true, Some("immich"))
        );
        assert_eq!(created.target, app.target);
    }

    #[tokio::test]
    async fn refuses_without_credentials_or_zone() {
        let w = world();
        *w.tokens.0.lock().unwrap() = None;
        assert!(matches!(
            w.publish().execute(request("a.example.com", None)).await,
            Err(DomainError::Invalid(_))
        ));
        let w = world();
        assert!(matches!(
            w.publish().execute(request("a.example.org", None)).await,
            Err(DomainError::Invalid(_))
        ));
    }

    #[tokio::test]
    async fn keeps_a_cname_already_pointing_at_the_tunnel_and_refuses_others() {
        let w = world();
        w.api.records.lock().unwrap().push((
            "ok.example.com".into(),
            DnsRecord {
                id: "theirs".into(),
                kind: "CNAME".into(),
                proxied: true,
                content: format!("{ID}.cfargotunnel.com"),
            },
        ));
        w.api.records.lock().unwrap().push((
            "taken.example.com".into(),
            DnsRecord {
                id: "a".into(),
                kind: "A".into(),
                proxied: false,
                content: "203.0.113.9".into(),
            },
        ));
        let p = w
            .publish()
            .execute(request("ok.example.com", None))
            .await
            .unwrap();
        assert_eq!(p.dns_record_id, None);
        assert!(matches!(
            w.publish().execute(request("taken.example.com", None)).await,
            Err(DomainError::Conflict(_))
        ));
    }

    #[tokio::test]
    async fn a_failure_undoes_route_and_record() {
        let w = world();
        let app = w
            .routes
            .insert(NewRoute {
                hostname: host("app.lar.local"),
                target: Upstream::parse("http://127.0.0.1:8080").unwrap(),
                gate: false,
                app_id: None,
            })
            .await
            .unwrap();
        *w.api.fail_ingress.lock().unwrap() = Some("app.example.com".into());
        assert!(
            w.publish()
                .execute(request("app.example.com", Some(app.id)))
                .await
                .is_err()
        );
        assert_eq!(w.routes.all().len(), 1);
        assert!(w.api.record_names().is_empty());
        assert!(w.publications.0.lock().unwrap().is_empty());
    }
}
