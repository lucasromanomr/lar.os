//! Tests for publication removal through the fake tunnel and route stores.

use lar_domain::gateway::{NewRoute, Upstream};

use super::super::publish::PublishRequest;
use super::super::publish::tests::{World, host, world};
use super::{PublicationResources, Unpublish};
use lar_domain::DomainError;
use lar_domain::cloudflare::{PublicationStore, TunnelStore};
use lar_domain::gateway::RouteRepository;

pub(in crate::cloudflare) fn unpublish(w: &World) -> Unpublish {
    Unpublish::new(
        PublicationResources::new(w.api.clone(), w.publications.clone()),
        w.tokens.clone(),
        w.tunnels.clone(),
        w.routes.clone(),
        w.addresses.clone(),
        "http://127.0.0.1:3000".into(),
        w.lock.clone(),
    )
}

#[tokio::test]
async fn protects_the_chosen_name_until_app_addresses_are_off() {
    use super::super::app_address_tests::{CONFIRMED, disable, enable, published};

    let (w, chosen, id) = published("lar.example.com").await;
    enable(&w)
        .execute(&chosen, None, None, false, CONFIRMED)
        .await
        .unwrap();
    let error = unpublish(&w).execute(id).await.unwrap_err();
    assert_eq!(error.code(), Some("app_addresses_name_in_use"));
    assert_eq!(w.publications.list().await.unwrap()[0].hostname, chosen);
    assert_eq!(w.api.record_names(), ["lar.example.com", "*.example.com"]);
    disable(&w).execute(false).await.unwrap();
    unpublish(&w).execute(id).await.unwrap();
}

#[tokio::test]
async fn removes_exactly_what_publishing_created() {
    let w = world();
    let app = w
        .routes
        .insert(NewRoute {
            hostname: host("app.lar.local"),
            target: Upstream::parse("http://127.0.0.1:8080").unwrap(),
            gate: true,
            app_id: None,
        })
        .await
        .unwrap();
    let p = w
        .publish()
        .execute(PublishRequest {
            hostname: host("app.example.com"),
            route_id: Some(app.id),
        })
        .await
        .unwrap();
    unpublish(&w).execute(p.id).await.unwrap();
    assert_eq!(w.routes.all(), vec![app]);
    assert!(w.api.record_names().is_empty());
    assert!(w.api.ingress.lock().unwrap().is_empty());
    assert!(w.publications.0.lock().unwrap().is_empty());
    assert!(matches!(
        unpublish(&w).execute(p.id).await,
        Err(DomainError::NotFound(_))
    ));
}

#[tokio::test]
async fn without_a_tunnel_only_the_local_side_goes() {
    let w = world();
    let p = w
        .publish()
        .execute(PublishRequest {
            hostname: host("lar.example.com"),
            route_id: None,
        })
        .await
        .unwrap();
    w.tunnels.clear().await.unwrap();
    *w.tokens.0.lock().unwrap() = None;
    unpublish(&w).execute(p.id).await.unwrap();
    assert!(w.publications.list().await.unwrap().is_empty());
    assert_eq!(w.api.record_names(), ["lar.example.com"]);
}

#[tokio::test]
async fn with_a_key_and_no_tunnel_the_dns_record_is_still_removed() {
    let w = world();
    let p = w
        .publish()
        .execute(PublishRequest {
            hostname: host("lar.example.com"),
            route_id: None,
        })
        .await
        .unwrap();
    w.tunnels.clear().await.unwrap();
    unpublish(&w).execute(p.id).await.unwrap();
    assert!(w.publications.0.lock().unwrap().is_empty());
    assert!(w.api.record_names().is_empty());
    assert_eq!(w.api.ingress.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn credential_or_tunnel_read_errors_leave_the_publication_and_its_owned_route() {
    let w = world();
    let original = w
        .routes
        .insert(NewRoute {
            hostname: host("internal.example.com"),
            target: Upstream::parse("http://127.0.0.1:8080").unwrap(),
            gate: true,
            app_id: Some("app".into()),
        })
        .await
        .unwrap();
    let p = w
        .publish()
        .execute(PublishRequest {
            hostname: host("app.example.com"),
            route_id: Some(original.id),
        })
        .await
        .unwrap();
    assert!(p.created_route);
    for credential_error in [true, false] {
        *w.tokens.1.lock().unwrap() = credential_error;
        *w.tunnels.fail_load().lock().unwrap() = !credential_error;
        assert!(unpublish(&w).execute(p.id).await.is_err());
        assert_eq!(w.publications.list().await.unwrap(), std::slice::from_ref(&p));
        assert_eq!(w.routes.all().len(), 2);
        assert_eq!(w.api.record_names(), ["app.example.com"]);
        assert_eq!(w.api.ingress.lock().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn changed_dns_is_left_alone_and_missing_dns_is_fine() {
    for change in ["missing", "name", "type", "target", "tunnel", "case and dot"] {
        let w = world();
        let p = w
            .publish()
            .execute(PublishRequest {
                hostname: host("app.example.com"),
                route_id: None,
            })
            .await
            .unwrap();
        {
            let mut records = w.api.records.lock().unwrap();
            let (name, record) = &mut records[0];
            match change {
                "missing" => records.clear(),
                "name" => *name = "other.example.com".into(),
                "type" => record.kind = "A".into(),
                "target" => record.content = "www.example.com".into(),
                "tunnel" => record.content = "different.cfargotunnel.com".into(),
                _ => {
                    *name = format!("{}.", name.to_ascii_uppercase());
                    record.content = format!("{}.", record.content.to_ascii_uppercase());
                }
            }
        }
        unpublish(&w).execute(p.id).await.unwrap();
        assert!(w.publications.list().await.unwrap().is_empty());
        let removed = matches!(change, "missing" | "case and dot");
        assert_eq!(w.api.record_names().is_empty(), removed, "{change}");
    }
}

#[tokio::test]
async fn an_older_origin_stays_and_a_ui_name_with_a_reused_record_stops_answering() {
    use lar_domain::cloudflare::NewPublication;

    let w = world();
    let p = w
        .publish()
        .execute(PublishRequest {
            hostname: host("old.example.com"),
            route_id: None,
        })
        .await
        .unwrap();
    w.api.ingress.lock().unwrap()[0].1 = "http://127.0.0.1:4000".into();
    unpublish(&w).execute(p.id).await.unwrap();
    assert_eq!(w.api.ingress.lock().unwrap()[0].0, "old.example.com");

    let reused = w
        .publications
        .insert(NewPublication {
            hostname: host("lar.example.com"),
            zone_id: "z1".into(),
            dns_record_id: None,
            route_id: None,
            created_route: false,
        })
        .await
        .unwrap();
    w.api
        .ingress
        .lock()
        .unwrap()
        .push((reused.hostname.to_string(), "http://127.0.0.1:3000".into()));
    unpublish(&w).execute(reused.id).await.unwrap();
    let ingress = w.api.ingress.lock().unwrap();
    assert_eq!(ingress.len(), 1);
    assert_eq!(ingress[0].0, "old.example.com");
}
