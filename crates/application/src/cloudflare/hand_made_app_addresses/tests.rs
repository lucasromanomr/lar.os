//! Direct rules retain their order and first-match behavior.

use super::*;
use crate::apps::fakes::app;
use lar_domain::cloudflare::{IngressSnapshot, Publication};
use lar_domain::gateway::{Route, Upstream};

fn host(name: &str) -> Hostname {
    Hostname::parse(name).unwrap()
}

fn rule(hostname: &str, service: &str) -> IngressRule {
    IngressRule {
        hostname: Some(hostname.into()),
        service: service.into(),
        rewrites_host: false,
        snapshot: IngressSnapshot {
            position: 0,
            original: String::new(),
        },
    }
}

#[test]
fn reports_distinct_names_in_rule_order_and_respects_existing_reservations() {
    let snapshot = AppAddressSnapshot {
        apps: vec![
            app("notes"),
            InstalledApp {
                web_port: Some(8282),
                ..app("shared-one")
            },
            InstalledApp {
                web_port: Some(8282),
                ..app("shared-two")
            },
        ],
        routes: vec![Route {
            id: 1,
            hostname: host("route.example.com"),
            target: Upstream::parse("http://127.0.0.1:8080").unwrap(),
            gate: true,
            app_id: Some("notes".into()),
            enabled: false,
        }],
        publications: vec![Publication {
            id: 1,
            hostname: host("published.example.com"),
            zone_id: "example".into(),
            dns_record_id: None,
            route_id: None,
            created_route: false,
        }],
        ..Default::default()
    };
    let notes = "http://127.0.0.1:8080";
    let rules = [
        rule("z.example.com", notes),
        rule("Z.EXAMPLE.COM.", notes),
        rule("shadowed.example.com", "http://192.0.2.5:8080"),
        rule("shadowed.example.com", notes),
        rule("shared.example.com", "http://127.0.0.1:8282"),
        rule("published.example.com", notes),
        rule("route.example.com", notes),
        rule("a.example.com", notes),
    ];
    let result = direct_hosts(&snapshot, &rules, &[], 3000);
    assert_eq!(
        result,
        BTreeMap::from([(
            snapshot.apps[0].id.clone(),
            vec![host("z.example.com"), host("a.example.com"),]
        )])
    );
}
