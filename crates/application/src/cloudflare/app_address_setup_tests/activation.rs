//! Activation and rollback of newly published names using fake ports.

use super::*;
use lar_domain::gateway::{NewRoute, RouteChange, RouteRepository, Upstream};

#[tokio::test]
async fn unknown_names_require_explicit_creation_and_publications_survive_disabling() {
    let w = world();
    let chosen = host(LAROS);
    let enable = enable(&w);
    let error = enable
        .execute(&chosen, None, None, false, CONFIRMED)
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some("app_addresses_name_not_published"));
    let error = enable
        .execute(
            &chosen,
            None,
            None,
            false,
            AppAddressConsent {
                expose_apps: false,
                ..CREATE
            },
        )
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some("app_addresses_confirmation_required"));
    assert!(w.api.records.lock().unwrap().is_empty());
    enable.execute(&chosen, None, None, false, CREATE).await.unwrap();
    let publications = w.publications.list().await.unwrap();
    assert_eq!(publications[0].hostname, chosen);
    assert!(publications[0].dns_record_id.is_some());
    assert!(publications[0].route_id.is_none());
    disable(&w).execute(false).await.unwrap();
    assert_eq!(w.publications.list().await.unwrap(), publications);
    assert_eq!(w.api.record_names(), [LAROS]);
    assert_eq!(
        setup(&w).execute().await.unwrap().zones[0].proposal,
        Some(SetupName::Published(chosen))
    );
}

#[tokio::test]
async fn each_write_failure_restores_the_previous_dns_and_ingress() {
    for step in [
        "name DNS",
        "name ingress",
        "publication",
        "wildcard DNS",
        "wildcard ingress",
        "settings",
    ] {
        let w = world();
        let ingress = vec![("app.example.com".into(), "http://127.0.0.1:4000".into())];
        let records = vec![("app.example.com".into(), cname("existing"))];
        *w.api.ingress.lock().unwrap() = ingress.clone();
        *w.api.records.lock().unwrap() = records.clone();
        match step {
            "name DNS" => *w.api.fail_dns_name.lock().unwrap() = Some(LAROS.into()),
            "name ingress" => *w.api.fail_ingress.lock().unwrap() = Some(LAROS.into()),
            "publication" => *w.publications.1.lock().unwrap() = true,
            "wildcard DNS" => *w.api.fail_dns_name.lock().unwrap() = Some(WILDCARD.into()),
            "wildcard ingress" => *w.api.fail_ingress.lock().unwrap() = Some(WILDCARD.into()),
            "settings" => *w.addresses.fail_save.lock().unwrap() = true,
            _ => unreachable!(),
        }
        assert!(
            enable(&w)
                .execute(&host(LAROS), None, None, false, CREATE)
                .await
                .is_err(),
            "{step}"
        );
        assert_eq!(*w.api.ingress.lock().unwrap(), ingress, "{step}");
        assert_eq!(*w.api.records.lock().unwrap(), records, "{step}");
        assert!(w.publications.list().await.unwrap().is_empty(), "{step}");
        assert!(w.addresses.load().await.unwrap().is_none(), "{step}");
    }
}

#[tokio::test]
async fn preexisting_resources_are_reused_or_refused_and_never_removed() {
    let w = world();
    let original = vec![
        (LAROS.into(), cname("existing")),
        (WILDCARD.into(), cname("existing-wildcard")),
    ];
    *w.api.records.lock().unwrap() = original.clone();
    w.api
        .ingress
        .lock()
        .unwrap()
        .push((WILDCARD.into(), "http://127.0.0.1:3000".into()));
    *w.addresses.fail_save.lock().unwrap() = true;
    assert!(
        enable(&w)
            .execute(&host(LAROS), None, None, false, CREATE)
            .await
            .is_err()
    );
    assert_eq!(*w.api.records.lock().unwrap(), original);
    assert_eq!(w.api.ingress.lock().unwrap()[0].0, WILDCARD);
    *w.addresses.fail_save.lock().unwrap() = false;
    enable(&w)
        .execute(&host(LAROS), None, None, false, CREATE)
        .await
        .unwrap();
    assert!(w.publications.list().await.unwrap()[0].dns_record_id.is_none());

    let w = world();
    let mut incompatible = cname("other");
    incompatible.proxied = false;
    w.api
        .records
        .lock()
        .unwrap()
        .extend([(LAROS.into(), cname("existing")), (LAROS.into(), incompatible)]);
    let before = w.api.records.lock().unwrap().clone();
    let error = enable(&w)
        .execute(&host(LAROS), None, None, false, CREATE)
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some("app_addresses_name_dns_taken"));
    assert!(w.api.ingress.lock().unwrap().is_empty());
    assert_eq!(*w.api.records.lock().unwrap(), before);
    let ingress = vec![(LAROS.into(), "http://127.0.0.1:4000".into())];
    *w.api.ingress.lock().unwrap() = ingress.clone();
    let error = enable(&w)
        .execute(&host(LAROS), None, None, false, CREATE)
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some("app_addresses_name_ingress_taken"));
    assert_eq!(*w.api.ingress.lock().unwrap(), ingress);
    assert_eq!(*w.api.records.lock().unwrap(), before);
}

#[tokio::test]
async fn preflight_reports_wildcard_conflicts_before_attempting_the_name_dns_write() {
    let w = world();
    *w.api.fail_dns_name.lock().unwrap() = Some(LAROS.into());
    w.api
        .ingress
        .lock()
        .unwrap()
        .push((WILDCARD.into(), "http://127.0.0.1:4000".into()));
    let error = enable(&w)
        .execute(&host(LAROS), None, None, false, CREATE)
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some("app_addresses_ingress_conflict"));
    let error = enable(&w)
        .execute(&host("laros.deep.example.com"), None, None, false, CREATE)
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some("app_addresses_unsupported_domain"));
    assert!(w.api.records.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_local_gateway_route_reserves_the_name_even_if_disabled() {
    let w = world();
    let chosen = host(LAROS);
    let route = w
        .routes
        .insert(NewRoute {
            hostname: chosen.clone(),
            target: Upstream::parse("http://127.0.0.1:4000").unwrap(),
            gate: true,
            app_id: None,
        })
        .await
        .unwrap();
    for enabled in [true, false] {
        w.routes
            .update(
                route.id,
                RouteChange {
                    enabled: Some(enabled),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let error = enable(&w)
            .execute(&chosen, None, None, false, CREATE)
            .await
            .unwrap_err();
        assert_eq!(error.code(), Some("app_addresses_name_route_taken"));
        assert!(w.api.records.lock().unwrap().is_empty());
        assert!(w.api.ingress.lock().unwrap().is_empty());
    }
}
