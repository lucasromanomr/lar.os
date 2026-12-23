//! Publication behavior using the shared tunnel and DNS fakes.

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
