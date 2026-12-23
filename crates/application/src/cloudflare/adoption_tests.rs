//! Hand-made LarOS names, preflight refusals and activation compensation.

use lar_domain::DomainError;
use lar_domain::cloudflare::{AppAddressStore, ConnectorState, DnsRecord, PublicationStore, TunnelHost};
use lar_domain::gateway::Hostname;

use super::app_address_tests::{CONFIRMED, disable};
use super::fake::{ID, LocalNetwork};
use super::publish::tests::{World, host, world};
use super::{AppAddressChoice, AppAddressTunnel, EnableAppAddresses, GetAppAddresses, ResolveTunnelHost};
use crate::apps::fakes::Repo;
use std::sync::Arc;

const CHOSEN: &str = "lar.example.com";
const OTHER: &str = "other.example.com";
const APP: &str = "pihole.example.com";
const LAN: &str = "http://192.168.1.12:3000";
const LOOPBACK: &str = "http://127.0.0.1:3000";

fn manual(service: &str) -> (World, Hostname) {
    let w = world();
    *w.connector.state.lock().unwrap() = ConnectorState::Running;
    w.api.ingress.lock().unwrap().extend([
        (APP.into(), "http://192.168.1.12:8080".into()),
        (CHOSEN.into(), service.into()),
    ]);
    w.api.records.lock().unwrap().push((
        CHOSEN.into(),
        DnsRecord {
            id: "hand-made".into(),
            kind: "CNAME".into(),
            content: format!("{ID}.cfargotunnel.com."),
            proxied: true,
        },
    ));
    (w, host(CHOSEN))
}

fn enable(w: &World, port: u16) -> EnableAppAddresses {
    EnableAppAddresses::new(
        w.app_address_tunnel(port),
        w.connector.clone(),
        w.publications.clone(),
        w.addresses.clone(),
        w.routes.clone(),
        w.lock.clone(),
    )
}

#[tokio::test]
async fn accepts_an_owned_lan_address_with_an_explicit_or_default_http_port() {
    for (service, port) in [
        (LAN, 3000),
        ("http://192.168.1.12", 80),
        ("http://192.168.1.12:80", 80),
    ] {
        let (w, chosen) = manual(service);
        enable(&w, port)
            .execute(&chosen, None, Some(&chosen), false, CONFIRMED)
            .await
            .unwrap();
        let rules = w.api.ingress.lock().unwrap();
        assert_eq!(rules[0], (APP.into(), "http://192.168.1.12:8080".into()));
        assert_eq!(rules[1], (CHOSEN.into(), format!("http://127.0.0.1:{port}")));
        assert_eq!(rules[2].0, "*.example.com");
    }
}

#[tokio::test]
async fn adoption_keeps_the_device_publication_when_turned_off_and_uses_it_on_again() {
    let (w, chosen) = manual(LAN);
    let resolver = ResolveTunnelHost::new(
        w.addresses.clone(),
        w.publications.clone(),
        w.routes.clone(),
        Arc::new(Repo(Vec::new())),
        3000,
    );
    let activation = enable(&w, 3000);
    activation
        .execute(&chosen, None, Some(&chosen), false, CONFIRMED)
        .await
        .unwrap();
    let p = w.publications.list().await.unwrap().remove(0);
    assert_eq!(p.hostname, chosen);
    assert_eq!(p.route_id, None);
    assert_eq!(p.dns_record_id, None);
    assert!(!p.created_route);
    assert_eq!(resolver.execute(CHOSEN).await.unwrap(), TunnelHost::LarOS);

    disable(&w).execute(false).await.unwrap();
    assert_eq!(
        w.publications.list().await.unwrap().as_slice(),
        std::slice::from_ref(&p)
    );
    assert_eq!(w.api.record_names(), [CHOSEN]);
    assert_eq!(w.api.ingress.lock().unwrap()[1].1, LOOPBACK);
    assert_eq!(resolver.execute(CHOSEN).await.unwrap(), TunnelHost::Disabled);

    // An existing publication needs no adoption and therefore no connector preflight.
    *w.api.clients.lock().unwrap() = Some(2);
    activation
        .execute(&chosen, None, None, false, CONFIRMED)
        .await
        .unwrap();
    assert_eq!(w.publications.list().await.unwrap(), [p]);
    assert_eq!(resolver.execute(CHOSEN).await.unwrap(), TunnelHost::LarOS);
}

#[tokio::test]
async fn a_different_hand_made_laros_name_blocks_activation_even_if_host_came_over_lan() {
    let (w, chosen) = manual(LAN);
    w.api.ingress.lock().unwrap().push((OTHER.into(), LAN.into()));
    let activation = enable(&w, 3000);
    let error = activation
        .execute(&chosen, None, Some(&host(OTHER)), false, CONFIRMED)
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some("app_addresses_use_chosen_name"));
    assert_eq!(error.param("host"), Some(OTHER));
    let error = activation
        .execute(&chosen, None, None, false, CONFIRMED)
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some("app_addresses_unpublished_ingress"));
    assert_eq!(error.param("hosts"), Some(OTHER));
    assert!(w.publications.list().await.unwrap().is_empty());
    assert_eq!(w.api.ingress.lock().unwrap()[1].1, LAN);

    // A rule for a different service on the same machine cannot trigger the refusal.
    w.api.ingress.lock().unwrap()[2].1 = "http://192.168.1.12:8050".into();
    activation
        .execute(&chosen, None, Some(&host(OTHER)), false, CONFIRMED)
        .await
        .unwrap();
    assert_eq!(w.api.ingress.lock().unwrap()[2].1, "http://192.168.1.12:8050");
}

#[tokio::test]
async fn refuses_to_move_the_origin_until_exactly_one_connector_is_connected() {
    for (state, clients, expected) in [
        (ConnectorState::Stopped, 1, "app_addresses_connector_not_running"),
        (ConnectorState::Running, 0, "app_addresses_connector_disconnected"),
        (ConnectorState::Running, 2, "app_addresses_multiple_connectors"),
    ] {
        let (w, chosen) = manual(LAN);
        *w.connector.state.lock().unwrap() = state;
        *w.api.clients.lock().unwrap() = Some(clients);
        let error = enable(&w, 3000)
            .execute(&chosen, None, None, false, CONFIRMED)
            .await
            .unwrap_err();
        assert_eq!(error.code(), Some(expected));
        assert!(w.publications.list().await.unwrap().is_empty());
        assert_eq!(w.api.ingress.lock().unwrap()[1].1, LAN);
        assert_eq!(w.api.record_names(), [CHOSEN]);
    }
}

#[tokio::test]
async fn a_lan_only_http_listener_cannot_adopt_an_origin_to_loopback() {
    let (w, chosen) = manual(LAN);
    let remote = AppAddressTunnel::new(
        w.api.clone(),
        w.tokens.clone(),
        w.tunnels.clone(),
        Arc::new(LocalNetwork),
        ([192, 168, 1, 12], 3000).into(),
    );
    let activation = EnableAppAddresses::new(
        remote.clone(),
        w.connector.clone(),
        w.publications.clone(),
        w.addresses.clone(),
        w.routes.clone(),
        w.lock.clone(),
    );
    let error = activation
        .execute(&chosen, None, None, false, CONFIRMED)
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some("app_addresses_http_loopback_unavailable"));
    assert!(w.publications.list().await.unwrap().is_empty());
    assert_eq!(w.api.ingress.lock().unwrap()[1].1, LAN);
    let state = GetAppAddresses::new(
        remote,
        w.addresses.clone(),
        w.publications.clone(),
        w.routes.clone(),
        Arc::new(Repo(Vec::new())),
    );
    assert!(state.execute().await.unwrap().choices.is_empty());
}

#[tokio::test]
async fn refuses_host_overrides_and_requires_the_existing_proxied_cname() {
    for failure in ["host override", "missing", "unproxied", "wrong target"] {
        let (w, chosen) = manual(LAN);
        match failure {
            "host override" => *w.api.rewrites_host.lock().unwrap() = true,
            "missing" => w.api.records.lock().unwrap().clear(),
            "unproxied" => w.api.records.lock().unwrap()[0].1.proxied = false,
            _ => w.api.records.lock().unwrap()[0].1.content = "unrelated.example.com".into(),
        }
        let error = enable(&w, 3000)
            .execute(&chosen, None, None, false, CONFIRMED)
            .await
            .unwrap_err();
        assert_eq!(
            error.code(),
            Some(if failure == "host override" {
                "app_addresses_ingress_host_override"
            } else {
                "app_addresses_adoption_dns"
            })
        );
        assert!(w.publications.list().await.unwrap().is_empty());
        assert_eq!(w.api.ingress.lock().unwrap()[1].1, LAN);
    }
}

#[tokio::test]
async fn failures_restore_the_ordered_rules_and_leave_the_manual_cname_in_place() {
    for step in ["publication", "rewrite", "dns", "ingress", "setting"] {
        let (w, chosen) = manual(LAN);
        let rules = w.api.ingress.lock().unwrap().clone();
        let records = w.api.records.lock().unwrap().clone();
        match step {
            "publication" => *w.publications.1.lock().unwrap() = true,
            "rewrite" => *w.api.fail_after_rewrite.lock().unwrap() = true,
            "dns" => *w.api.fail_dns_create.lock().unwrap() = true,
            "ingress" => *w.api.fail_ingress.lock().unwrap() = Some("*.example.com".into()),
            _ => *w.addresses.fail_save.lock().unwrap() = true,
        }
        assert!(
            enable(&w, 3000)
                .execute(&chosen, None, None, false, CONFIRMED)
                .await
                .is_err(),
            "{step}"
        );
        assert_eq!(*w.api.ingress.lock().unwrap(), rules, "{step}");
        assert_eq!(*w.api.records.lock().unwrap(), records, "{step}");
        assert!(w.publications.list().await.unwrap().is_empty(), "{step}");
        assert_eq!(w.addresses.load().await.unwrap(), None, "{step}");
    }
}

#[tokio::test]
async fn lists_manual_choices_with_the_current_service_and_tolerates_a_missing_token() {
    let (w, chosen) = manual(LAN);
    let state = GetAppAddresses::new(
        w.app_address_tunnel(3000),
        w.addresses.clone(),
        w.publications.clone(),
        w.routes.clone(),
        Arc::new(Repo(Vec::new())),
    );
    assert_eq!(
        state.execute().await.unwrap().choices,
        [AppAddressChoice {
            hostname: chosen.clone(),
            hand_made: true,
            service: Some(LAN.into()),
        }]
    );

    *w.tokens.0.lock().unwrap() = None;
    *w.api.fail_zones.lock().unwrap() = true;
    assert!(state.execute().await.unwrap().choices.is_empty());
    assert!(matches!(
        enable(&w, 3000)
            .execute(&chosen, None, None, false, CONFIRMED)
            .await,
        Err(DomainError::Invalid(_))
    ));
}
