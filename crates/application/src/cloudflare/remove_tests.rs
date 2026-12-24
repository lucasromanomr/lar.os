//! Remote removal ordering, ownership checks and recovery.

use lar_domain::cloudflare::{
    AppAddressScope, AppAddressSettings, AppAddressStore, ConnectorState, TunnelConnector, TunnelStore,
};
use lar_domain::gateway::Hostname;

use super::ConnectRequest;
use super::connect_tests::world;
use super::fake::token;

#[tokio::test]
async fn remote_delete_requires_ownership_and_a_credential() {
    let w = world();
    w.store.save(&token()).await.unwrap();
    assert_eq!(
        w.remove.execute(true).await.unwrap_err().code(),
        Some("cloudflare_tunnel_not_ours")
    );
    w.store.save_created(&token()).await.unwrap();
    *w.credential.0.lock().unwrap() = None;
    assert_eq!(
        w.remove.execute(true).await.unwrap_err().code(),
        Some("cloudflare_token_missing")
    );
    assert!(w.admin.calls.lock().unwrap().is_empty());
    assert_eq!(*w.connector.stops.lock().unwrap(), 0);
    assert!(w.store.created_by_laros().await.unwrap());
    w.remove.execute(false).await.unwrap();
    assert!(w.admin.calls.lock().unwrap().is_empty());
    assert!(w.store.load().await.unwrap().is_none());
}

#[tokio::test]
async fn remote_failure_restores_connector_trust_and_saved_token() {
    for (step, failure, expected) in [
        (
            "clean",
            "cloudflare_tunnel_permission",
            "cloudflare_tunnel_permission",
        ),
        ("delete", "other_error", "cloudflare_tunnel_delete_failed"),
    ] {
        let w = world();
        w.connect.execute(ConnectRequest::default()).await.unwrap();
        w.admin.calls.lock().unwrap().clear();
        *w.admin.failure.lock().unwrap() = Some((step, failure));
        assert_eq!(w.remove.execute(true).await.unwrap_err().code(), Some(expected));
        assert!(w.trust.cloudflare());
        assert_eq!(w.connector.state().await.unwrap(), ConnectorState::Running);
        assert!(w.store.created_by_laros().await.unwrap());
        assert_eq!(w.store.load().await.unwrap(), Some(token()));
        assert_eq!(*w.connector.stops.lock().unwrap(), 1);
        assert_eq!(w.connector.inner.started.lock().unwrap().len(), 2);
        if step == "clean" {
            assert_eq!(w.admin.calls.lock().unwrap().as_slice(), ["clean"]);
        } else {
            assert_eq!(w.admin.calls.lock().unwrap().as_slice(), ["clean", "delete"]);
        }
    }
}

#[tokio::test]
async fn removes_connections_before_deleting_and_clearing_the_saved_token() {
    let w = world();
    w.connect.execute(ConnectRequest::default()).await.unwrap();
    w.admin.calls.lock().unwrap().clear();
    w.remove.execute(true).await.unwrap();
    assert_eq!(w.admin.calls.lock().unwrap().as_slice(), ["clean", "delete"]);
    assert_eq!(w.connector.state().await.unwrap(), ConnectorState::Absent);
    assert!(!w.trust.cloudflare());
    assert!(w.store.load().await.unwrap().is_none());
}

#[tokio::test]
async fn remote_failure_restores_previous_trust_even_when_connector_restart_fails() {
    for trusted in [true, false] {
        let w = world();
        w.connect.execute(ConnectRequest::default()).await.unwrap();
        w.trust.set_cloudflare(trusted);
        *w.connector.fail_start.lock().unwrap() = true;
        *w.admin.failure.lock().unwrap() = Some(("delete", "other_error"));

        assert_eq!(
            w.remove.execute(true).await.unwrap_err().code(),
            Some("cloudflare_tunnel_delete_failed")
        );
        assert_eq!(w.trust.cloudflare(), trusted);
        assert_eq!(w.store.load().await.unwrap(), Some(token()));
        assert!(w.store.created_by_laros().await.unwrap());
        assert_eq!(w.connector.inner.started.lock().unwrap().len(), 2);
    }
}

#[tokio::test]
async fn app_addresses_block_remote_deletion_but_not_a_local_disconnect() {
    let w = world();
    w.connect.execute(ConnectRequest::default()).await.unwrap();
    w.admin.calls.lock().unwrap().clear();
    let name = |value| Hostname::parse(value).unwrap();
    w.addresses
        .save(&AppAddressSettings {
            scope: AppAddressScope::new(name("laros.example.com"), name("example.com")).unwrap(),
            zone_id: "z1".into(),
            tunnel_id: token().tunnel_id().into(),
            origin: "http://127.0.0.1:3000".into(),
            dns_record_id: None,
            created_ingress: true,
            auto_new_apps: true,
        })
        .await
        .unwrap();

    assert_eq!(
        w.remove.execute(true).await.unwrap_err().code(),
        Some("app_addresses_tunnel_in_use")
    );
    assert!(w.admin.calls.lock().unwrap().is_empty());
    assert_eq!(*w.connector.stops.lock().unwrap(), 0);
    assert!(w.trust.cloudflare());
    assert_eq!(w.store.load().await.unwrap(), Some(token()));

    w.remove.execute(false).await.unwrap();
    assert!(w.store.load().await.unwrap().is_none());
}

#[tokio::test]
async fn deletes_owned_publication_dns_before_stopping_the_connector() {
    use lar_domain::cloudflare::{NewPublication, PublicationStore, TunnelApi};

    let w = world();
    w.connect.execute(ConnectRequest::default()).await.unwrap();
    w.admin.calls.lock().unwrap().clear();
    let credential = w.credential.0.lock().unwrap().clone().unwrap();
    let target = token().cname_target();
    for (host, owns_dns) in [("app.example.com", true), ("manual.example.com", false)] {
        let id = w
            .api
            .create_cname(&credential, "z1", host, &target)
            .await
            .unwrap();
        w.publications
            .insert(NewPublication {
                hostname: Hostname::parse(host).unwrap(),
                zone_id: "z1".into(),
                dns_record_id: owns_dns.then_some(id),
                route_id: None,
                created_route: false,
            })
            .await
            .unwrap();
    }
    *w.api.fail_dns_delete.lock().unwrap() = true;
    assert_eq!(
        w.remove.execute(true).await.unwrap_err().code(),
        Some("cloudflare_tunnel_dns_delete_failed"),
    );
    assert_eq!(*w.connector.stops.lock().unwrap(), 0);
    assert!(w.trust.cloudflare());
    assert!(w.admin.calls.lock().unwrap().is_empty());
    assert_eq!(w.api.record_names(), ["app.example.com", "manual.example.com"]);

    *w.api.fail_dns_delete.lock().unwrap() = false;
    *w.admin.failure.lock().unwrap() = Some(("delete", "other_error"));
    assert_eq!(
        w.remove.execute(true).await.unwrap_err().code(),
        Some("cloudflare_tunnel_delete_failed"),
    );
    assert_eq!(w.api.record_names(), ["manual.example.com"]);
    assert!(w.trust.cloudflare());

    *w.admin.failure.lock().unwrap() = None;
    w.admin.calls.lock().unwrap().clear();
    w.remove.execute(true).await.unwrap();
    assert_eq!(w.admin.calls.lock().unwrap().as_slice(), ["clean", "delete"]);
    assert_eq!(w.api.record_names(), ["manual.example.com"]);
    let publications = w.publications.list().await.unwrap();
    assert_eq!(publications.len(), 2);

    let unpublish = super::Unpublish::new(
        super::PublicationResources::new(w.api.clone(), w.publications.clone()),
        w.credential,
        w.store,
        std::sync::Arc::new(crate::gateway::fake::FakeRoutes::default()),
        w.addresses,
        "http://127.0.0.1:3000".into(),
        Default::default(),
    );
    unpublish.execute(publications[0].id).await.unwrap();
    assert_eq!(w.publications.list().await.unwrap(), [publications[1].clone()]);
}
