//! Exercises wildcard changes with in-memory Cloudflare and storage ports.

use lar_domain::DomainError;
use lar_domain::cloudflare::{AppAddressStore, DnsRecord, TunnelStore};
use lar_domain::gateway::Hostname;

use super::fake::{ID, alternate_token};
use super::publish::tests::{World, host, world};
use super::{DisableAppAddresses, EnableAppAddresses, PublishRequest};

pub(super) const CONFIRMED: super::AppAddressConsent = super::AppAddressConsent {
    expose_apps: true,
    change_ingress: true,
    create_name: false,
    auto_new_apps: true,
};

const ORIGIN: &str = "http://127.0.0.1:3000";
const WILD: &str = "*.example.com";

pub(super) async fn published(name: &str) -> (World, Hostname, i64) {
    let w = world();
    let chosen = host(name);
    let p = w
        .publish()
        .execute(PublishRequest {
            hostname: chosen.clone(),
            route_id: None,
        })
        .await
        .unwrap();
    (w, chosen, p.id)
}

pub(super) fn enable(w: &World) -> EnableAppAddresses {
    EnableAppAddresses::new(
        w.app_address_tunnel(3000),
        w.connector.clone(),
        w.publications.clone(),
        w.addresses.clone(),
        w.routes.clone(),
        w.lock.clone(),
    )
}

pub(super) fn disable(w: &World) -> DisableAppAddresses {
    DisableAppAddresses::new(
        w.api.clone(),
        w.tokens.clone(),
        w.tunnels.clone(),
        w.addresses.clone(),
        w.lock.clone(),
    )
}

fn has_wildcard(w: &World) -> (bool, bool) {
    (
        w.api.record_names().iter().any(|name| name == WILD),
        w.api.ingress.lock().unwrap().iter().any(|(host, _)| host == WILD),
    )
}

#[tokio::test]
async fn creates_one_wildcard_and_cleans_it_up_without_touching_specific_names() {
    let (w, chosen, _) = published("lar.example.com").await;
    enable(&w)
        .execute(&chosen, Some(&chosen), None, false, CONFIRMED)
        .await
        .unwrap();
    enable(&w)
        .execute(&chosen, None, None, false, CONFIRMED)
        .await
        .unwrap();
    let saved = w.addresses.load().await.unwrap().unwrap();
    assert_eq!(saved.scope.laros_name(), &chosen);
    assert_eq!(saved.tunnel_id, ID);
    assert!(saved.auto_new_apps);
    assert!(saved.created_ingress && saved.dns_record_id.is_some());

    disable(&w).execute(false).await.unwrap();
    disable(&w).execute(false).await.unwrap();
    assert_eq!(w.addresses.load().await.unwrap(), None);
    assert_eq!(has_wildcard(&w), (false, false));
    assert_eq!(w.api.record_names(), [chosen.as_str()]);
    assert_eq!(w.api.ingress.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn manual_activation_creates_the_wildcard_and_keeps_the_option_on_retry() {
    let (w, chosen, _) = published("lar.example.com").await;
    enable(&w)
        .execute(
            &chosen,
            None,
            None,
            false,
            super::AppAddressConsent {
                auto_new_apps: false,
                ..CONFIRMED
            },
        )
        .await
        .unwrap();
    enable(&w)
        .execute(&chosen, None, None, false, CONFIRMED)
        .await
        .unwrap();
    assert!(!w.addresses.load().await.unwrap().unwrap().auto_new_apps);
    assert_eq!(has_wildcard(&w), (true, true));
}

#[tokio::test]
async fn detects_reuse_independently_for_both_wildcard_resources() {
    for (dns, ingress) in [(true, false), (false, true), (true, true)] {
        let (w, chosen, _) = published("lar.example.com").await;
        if dns {
            w.api.records.lock().unwrap().push((
                WILD.into(),
                DnsRecord {
                    id: "existing".into(),
                    kind: "CNAME".into(),
                    content: format!("{ID}.cfargotunnel.com."),
                    proxied: true,
                },
            ));
        }
        if ingress {
            w.api.ingress.lock().unwrap().push((WILD.into(), ORIGIN.into()));
        }
        enable(&w)
            .execute(&chosen, None, None, false, CONFIRMED)
            .await
            .unwrap();
        let saved = w.addresses.load().await.unwrap().unwrap();
        assert_eq!(saved.dns_record_id.is_none(), dns);
        assert_eq!(!saved.created_ingress, ingress);
        disable(&w).execute(false).await.unwrap();
        assert_eq!(has_wildcard(&w), (dns, ingress));
    }
}

#[tokio::test]
async fn refuses_wildcard_dns_pointing_elsewhere_or_missing_proxying() {
    for (target, proxied) in [
        ("unrelated.example.com".into(), true),
        (format!("{ID}.cfargotunnel.com"), false),
    ] {
        let (w, chosen, _) = published("lar.example.com").await;
        w.api.records.lock().unwrap().push((
            WILD.into(),
            DnsRecord {
                id: "existing".into(),
                kind: "CNAME".into(),
                content: target,
                proxied,
            },
        ));
        let error = enable(&w)
            .execute(&chosen, None, None, false, CONFIRMED)
            .await
            .unwrap_err();
        assert_eq!(error.code(), Some("app_addresses_dns_conflict"));
        assert_eq!(has_wildcard(&w), (true, false));
        assert_eq!(w.addresses.load().await.unwrap(), None);
    }
}

#[tokio::test]
async fn activation_undoes_only_owned_resources_at_each_failed_write() {
    for step in ["dns", "ingress", "settings", "reuse"] {
        let (w, chosen, _) = published("lar.example.com").await;
        match step {
            "dns" => *w.api.fail_dns_create.lock().unwrap() = true,
            "ingress" => *w.api.fail_ingress.lock().unwrap() = Some(WILD.into()),
            "settings" => *w.addresses.fail_save.lock().unwrap() = true,
            _ => {
                *w.addresses.fail_save.lock().unwrap() = true;
                w.api.ingress.lock().unwrap().push((WILD.into(), ORIGIN.into()));
            }
        }
        assert!(
            enable(&w)
                .execute(
                    &chosen,
                    None,
                    None,
                    false,
                    super::AppAddressConsent {
                        auto_new_apps: false,
                        ..CONFIRMED
                    }
                )
                .await
                .is_err(),
            "{step}"
        );
        assert_eq!(has_wildcard(&w), (false, step == "reuse"), "{step}");
        assert_eq!(w.api.record_names(), [chosen.as_str()]);
        assert_eq!(w.addresses.load().await.unwrap(), None);
    }
}

#[tokio::test]
async fn disable_restores_owned_resources_at_each_failed_write_and_can_retry() {
    for step in ["ingress", "settings", "dns"] {
        let (w, chosen, _) = published("lar.example.com").await;
        enable(&w)
            .execute(&chosen, None, None, false, CONFIRMED)
            .await
            .unwrap();
        let saved = w.addresses.load().await.unwrap();
        let fail = match step {
            "ingress" => &w.api.fail_ingress_remove,
            "settings" => &w.addresses.fail_clear,
            _ => &w.api.fail_dns_delete,
        };
        *fail.lock().unwrap() = true;
        assert!(disable(&w).execute(false).await.is_err(), "{step}");
        assert_eq!(has_wildcard(&w), (true, true), "{step}");
        assert_eq!(w.addresses.load().await.unwrap(), saved);
        *fail.lock().unwrap() = false;
        disable(&w).execute(false).await.unwrap();
        assert_eq!(has_wildcard(&w), (false, false));
    }
}

#[tokio::test]
async fn missing_credentials_only_clear_locally_and_a_new_tunnel_keeps_its_ingress() {
    for step in ["token", "removed tunnel", "new tunnel"] {
        let (w, chosen, _) = published("lar.example.com").await;
        enable(&w)
            .execute(&chosen, None, None, false, CONFIRMED)
            .await
            .unwrap();
        match step {
            "token" => *w.tokens.0.lock().unwrap() = None,
            "removed tunnel" => w.tunnels.clear().await.unwrap(),
            _ => w.tunnels.save(&alternate_token()).await.unwrap(),
        }
        disable(&w).execute(false).await.unwrap();
        assert_eq!(has_wildcard(&w), (step != "new tunnel", true));
        assert_eq!(w.addresses.load().await.unwrap(), None);
    }
}

#[tokio::test]
async fn activation_rejects_other_tunnel_names_and_lists_hand_managed_laros_names() {
    let (w, chosen, _) = published("lar.example.com").await;
    let error = enable(&w)
        .execute(&chosen, Some(&host("other.example.com")), None, false, CONFIRMED)
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some("app_addresses_use_chosen_name"));
    w.api.ingress.lock().unwrap().extend([
        ("other.example.com".into(), ORIGIN.into()),
        ("also.example.com".into(), "http://localhost:3000/".into()),
        ("app.example.com".into(), "http://localhost:8096".into()),
        ("another.other.org".into(), ORIGIN.into()),
        ("*.deep.example.com".into(), ORIGIN.into()),
    ]);
    let error = enable(&w)
        .execute(&chosen, None, None, false, CONFIRMED)
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some("app_addresses_unpublished_ingress"));
    assert_eq!(
        error.param("hosts"),
        Some("*.deep.example.com, also.example.com, other.example.com")
    );
    assert_eq!(has_wildcard(&w), (false, false));
}

#[tokio::test]
async fn activation_requires_a_shallow_laros_publication_and_writes_are_blocked_in_trial() {
    let (w, deep, _) = published("lar.deep.example.com").await;
    for (chosen, code) in [
        (
            host("unpublished.example.com"),
            "app_addresses_name_not_published",
        ),
        (deep.clone(), "app_addresses_name_depth"),
    ] {
        let error = enable(&w)
            .execute(&chosen, None, None, false, CONFIRMED)
            .await
            .unwrap_err();
        assert_eq!(error.code(), Some(code));
    }
    assert!(matches!(
        enable(&w).execute(&deep, None, None, true, CONFIRMED).await,
        Err(DomainError::TrialMode)
    ));
    assert!(matches!(
        disable(&w).execute(true).await,
        Err(DomainError::TrialMode)
    ));
    assert_eq!(has_wildcard(&w), (false, false));
}

#[tokio::test]
async fn publications_and_wildcard_changes_share_the_tunnel_lock() {
    use std::pin::pin;

    let (w, chosen, _) = published("lar.example.com").await;
    let publisher = w.publish();
    let enable = enable(&w);
    let changing_tunnel = w.lock.acquire().await;

    let mut publish = pin!(publisher.execute(PublishRequest {
        hostname: host("other.example.com"),
        route_id: None,
    }));
    let mut activation = pin!(enable.execute(&chosen, None, None, false, CONFIRMED));
    assert!(futures_util::poll!(&mut publish).is_pending());
    assert!(futures_util::poll!(&mut activation).is_pending());
    drop(changing_tunnel);

    publish.await.unwrap();
    activation.await.unwrap();
}
