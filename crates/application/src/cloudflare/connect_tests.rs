//! Connection and removal tests through the tunnel use cases.

use std::sync::Arc;

use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    CloudflareCredential, CloudflareDisplayName, ConnectorState, TunnelConnector, TunnelStore,
};

use super::connect_fake::{Addresses, Connector, FakeAdmin, tunnel};
use super::fake::{FakeAddressStore, FakeApi, FakePublications, FakeStore, FakeTokens, ID, token};
use super::{
    ConnectOutcome, ConnectRequest, ConnectTunnel, RemoveTunnel, SetTunnel, TunnelChoice, TunnelLock,
};
use crate::gateway::ProxyTrust;

pub(super) struct World {
    pub(super) connect: ConnectTunnel,
    pub(super) remove: RemoveTunnel,
    pub(super) admin: Arc<FakeAdmin>,
    pub(super) store: Arc<FakeStore>,
    pub(super) credential: Arc<FakeTokens>,
    pub(super) connector: Arc<Connector>,
    pub(super) trust: ProxyTrust,
    pub(super) addresses: Arc<FakeAddressStore>,
    pub(super) api: Arc<FakeApi>,
    pub(super) publications: Arc<FakePublications>,
}

pub(super) fn world() -> World {
    let store = Arc::new(FakeStore::default());
    let connector = Arc::new(Connector::default());
    let credential = Arc::new(FakeTokens::with_token());
    let admin = Arc::new(FakeAdmin::default());
    let trust = ProxyTrust::default();
    let lock = TunnelLock::default();
    let addresses = Arc::new(FakeAddressStore::default());
    let set = SetTunnel::new(store.clone(), connector.clone(), trust.clone(), lock.clone());
    let connect = ConnectTunnel::new(
        credential.clone(),
        store.clone(),
        admin.clone(),
        Arc::new(Addresses),
        set,
        3000,
    );
    let api = Arc::new(FakeApi::default());
    let publications = Arc::new(FakePublications::default());
    let remove = RemoveTunnel::new(
        store.clone(),
        connector.clone(),
        trust.clone(),
        lock,
        credential.clone(),
        admin.clone(),
        addresses.clone(),
        super::PublicationResources::new(api.clone(), publications.clone()),
    );
    World {
        connect,
        remove,
        admin,
        store,
        credential,
        connector,
        trust,
        addresses,
        api,
        publications,
    }
}

pub(super) fn replacement() -> ApiToken {
    ApiToken::parse("a-replacement-fixture-token").unwrap()
}

fn use_tunnel(id: &str) -> ConnectRequest {
    ConnectRequest {
        api_token: Some(replacement()),
        choice: Some(TunnelChoice::Use(id.into())),
        ..Default::default()
    }
}

#[tokio::test]
async fn a_saved_tunnel_takes_priority_over_a_new_choice() {
    let w = world();
    let name = CloudflareDisplayName::new("Saved account");
    w.store
        .save_connection(&token(), name.as_ref(), false)
        .await
        .unwrap();
    let result = w
        .connect
        .execute(ConnectRequest {
            api_token: Some(replacement()),
            choice: Some(TunnelChoice::Create),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(matches!(result, ConnectOutcome::Connected));
    assert_eq!(w.admin.calls.lock().unwrap().as_slice(), ["saved"]);
    assert_eq!(w.credential.token().await.unwrap(), Some(replacement()));
    assert_eq!(w.store.load().await.unwrap(), Some(token()));
    assert!(w.connector.inner.started.lock().unwrap().is_empty());
    assert_eq!(w.store.load_saved().await.unwrap().unwrap().account_name, name);
}

async fn assert_failed_read(w: &World, step: &'static str, code: &'static str, calls: &[&str]) {
    *w.admin.failure.lock().unwrap() = Some((step, code));
    let previous = w.credential.token().await.unwrap().unwrap();
    assert_ne!(previous, replacement());
    let error = w.connect.execute(use_tunnel(ID)).await.unwrap_err();
    assert_eq!(error.code(), Some(code));
    assert_eq!(w.credential.token().await.unwrap(), Some(previous));
    assert_eq!(w.admin.calls.lock().unwrap().as_slice(), calls);
}

#[tokio::test]
async fn unreadable_saved_tunnel_keeps_the_existing_tunnel_and_credential() {
    let w = world();
    w.store.save(&token()).await.unwrap();
    assert_failed_read(&w, "saved", "cloudflare_tunnel_unreadable", &["saved"]).await;
    assert_eq!(w.store.load().await.unwrap(), Some(token()));
}

#[tokio::test]
async fn refused_api_token_leaves_the_previous_token_stored() {
    assert_failed_read(&world(), "zones", "cloudflare_token_refused", &["zones"]).await;
}

#[tokio::test]
async fn missing_dns_permission_stops_connect_before_tunnel_discovery() {
    assert_failed_read(&world(), "dns", "cloudflare_dns_permission", &["zones", "dns"]).await;
}

#[tokio::test]
async fn missing_tunnel_permission_stops_connect_at_the_tunnel_list() {
    assert_failed_read(
        &world(),
        "list",
        "cloudflare_tunnel_permission",
        &["zones", "dns", "list"],
    )
    .await;
}

#[tokio::test]
async fn failed_ingress_or_token_read_keeps_the_previous_credential() {
    for (step, calls) in [
        ("ingress", &["zones", "dns", "list", "ingress"][..]),
        ("token", &["zones", "dns", "list", "ingress", "token"][..]),
    ] {
        let w = world();
        *w.admin.tunnels.lock().unwrap() = vec![tunnel(false)];
        *w.admin.ingress.lock().unwrap() = vec![("laros.example.com".into(), "http://localhost:3000".into())];
        assert_failed_read(&w, step, "cloudflare_tunnel_permission", calls).await;
    }
}

#[tokio::test]
async fn offers_candidates_on_loopback_and_lan_then_reuses_without_remote_writes() {
    let w = world();
    w.admin.zones.lock().unwrap()[0].account.as_mut().unwrap().name = "Home\n network".into();
    *w.admin.tunnels.lock().unwrap() = vec![tunnel(false)];
    *w.admin.ingress.lock().unwrap() = [
        ("loop.example.com", "http://127.2.3.4:3000"),
        ("laros.example.com", "http://192.0.2.4:3000"),
        ("app.example.com", "http://192.0.2.4:3001"),
        ("", "http://192.0.2.4:3000"),
    ]
    .into_iter()
    .map(|(h, s)| (h.into(), s.into()))
    .collect();
    let ConnectOutcome::ChooseTunnel(candidates) =
        w.connect.execute(ConnectRequest::default()).await.unwrap()
    else {
        panic!("expected a tunnel choice")
    };
    assert_eq!(candidates[0].hostnames, ["laros.example.com", "loop.example.com"]);
    assert!(candidates[0].tunnel.connector_running);
    w.admin.calls.lock().unwrap().clear();
    assert!(matches!(
        w.connect.execute(use_tunnel(ID)).await.unwrap(),
        ConnectOutcome::Connected
    ));
    assert_eq!(
        w.admin.calls.lock().unwrap().as_slice(),
        ["zones", "dns", "list", "ingress", "token"]
    );
    assert!(!w.store.created_by_laros().await.unwrap());
    let saved = w.store.load_saved().await.unwrap().unwrap();
    assert_eq!(saved.account_name.unwrap().as_str(), "Home network");
}

#[tokio::test]
async fn rejects_unknown_local_and_mismatched_tunnels() {
    let w = world();
    *w.admin.tunnels.lock().unwrap() = vec![tunnel(true)];
    *w.admin.ingress.lock().unwrap() = vec![("laros.example.com".into(), "http://localhost:3000".into())];
    for (id, code) in [
        ("unknown", "cloudflare_tunnel_not_candidate"),
        (ID, "cloudflare_tunnel_local"),
    ] {
        assert_eq!(
            w.connect.execute(use_tunnel(id)).await.unwrap_err().code(),
            Some(code)
        );
    }
    w.admin.tunnels.lock().unwrap()[0].managed_locally = false;
    w.admin.tunnels.lock().unwrap()[0].id = "different".into();
    let error = w.connect.execute(use_tunnel("different")).await.unwrap_err();
    assert!(!format!("{error:?}").contains(super::fake::TOKEN));
    assert!(w.store.load().await.unwrap().is_none());
    assert_ne!(w.credential.token().await.unwrap(), Some(replacement()));
}

#[tokio::test]
async fn creates_with_the_next_available_name_and_records_ownership() {
    let w = world();
    w.admin.zones.lock().unwrap()[0].account.as_mut().unwrap().name = "Home account".into();
    *w.admin.conflicts.lock().unwrap() = 2;
    assert!(matches!(
        w.connect.execute(ConnectRequest::default()).await.unwrap(),
        ConnectOutcome::Connected
    ));
    assert_eq!(
        &w.admin.calls.lock().unwrap()[3..],
        [
            "create LarOS example.com",
            "create LarOS example.com 2",
            "create LarOS example.com 3",
            "token",
        ]
    );
    assert_eq!(w.store.load().await.unwrap(), Some(token()));
    assert!(w.store.created_by_laros().await.unwrap());
    let saved = w.store.load_saved().await.unwrap().unwrap();
    assert_eq!(saved.account_name.unwrap().as_str(), "Home account");
    assert!(w.trust.cloudflare());
}

#[tokio::test]
async fn creation_rolls_back_after_token_start_or_save_failure() {
    for step in ["token", "start", "save"] {
        let w = world();
        match step {
            "token" => *w.admin.failure.lock().unwrap() = Some(("token", "bad_token")),
            "start" => *w.connector.fail_start.lock().unwrap() = true,
            _ => *w.store.fail_save().lock().unwrap() = true,
        }
        let error = w.connect.execute(ConnectRequest::default()).await.unwrap_err();
        match step {
            "token" => assert_eq!(error.code(), Some("bad_token")),
            "start" => assert!(matches!(error, lar_domain::DomainError::Unavailable("connector"))),
            _ => assert!(error.to_string().contains("disk full")),
        }
        assert_eq!(&w.admin.calls.lock().unwrap()[4..], ["token", "clean", "delete"]);
        assert_eq!(*w.connector.stops.lock().unwrap(), 1);
        assert_eq!(w.connector.state().await.unwrap(), ConnectorState::Absent);
        assert!(w.store.load().await.unwrap().is_none());
        assert!(!w.trust.cloudflare());
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_connects_create_one_tunnel() {
    let w = world();
    let a = w.connect.clone();
    let b = w.connect.clone();
    let (a, b) = tokio::join!(
        a.execute(ConnectRequest::default()),
        b.execute(ConnectRequest::default())
    );
    assert!(matches!(a.unwrap(), ConnectOutcome::Connected));
    assert!(matches!(b.unwrap(), ConnectOutcome::Connected));
    assert_eq!(
        w.admin.calls.lock().unwrap().as_slice(),
        [
            "zones",
            "dns",
            "list",
            "create LarOS example.com",
            "token",
            "saved"
        ]
    );
}
