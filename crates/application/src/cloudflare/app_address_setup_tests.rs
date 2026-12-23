//! Fake-only setup discovery, safe publication, and compensation tests.

use std::sync::Arc;

use lar_domain::certificates::{AcmeSettingsStore, ApiToken};
use lar_domain::cloudflare::{AppAddressStore, DnsRecord, PublicationStore, TunnelStore, Zone};

use super::app_address_tests::{CONFIRMED, disable, enable};
use super::fake::{ID, token};
use super::publish::tests::{World, host, world};
use super::{AppAddressConsent, GetAppAddressSetup, PreviewAppAddresses, PublishRequest, SetupName};
use crate::apps::fakes::{Repo, app};

const LAROS: &str = "laros.example.com";
const WILDCARD: &str = "*.example.com";
const CREATE: AppAddressConsent = AppAddressConsent {
    create_name: true,
    ..CONFIRMED
};

fn setup(w: &World) -> GetAppAddressSetup {
    GetAppAddressSetup::new(w.app_address_tunnel(3000), w.publications.clone())
}

fn zone(id: &str, name: &str) -> Zone {
    Zone {
        id: id.into(),
        name: name.into(),
    }
}

fn cname(id: &str) -> DnsRecord {
    DnsRecord {
        id: id.into(),
        kind: "CNAME".into(),
        content: format!("{ID}.cfargotunnel.com"),
        proxied: true,
    }
}

#[tokio::test]
async fn setup_waits_for_both_saved_credentials_in_either_order() {
    for tunnel_first in [true, false] {
        let w = world();
        w.tunnels.clear().await.unwrap();
        *w.tokens.0.lock().unwrap() = None;
        *w.api.fail_zones.lock().unwrap() = true;
        let read = setup(&w);
        let neither = read.execute().await.unwrap();
        assert!(neither.missing_tunnel && neither.missing_token);
        assert!(neither.zones.is_empty());
        let api_token = ApiToken::parse("abcdefghijklmnopqrstuvwxyz").unwrap();
        if tunnel_first {
            w.tunnels.save(&token()).await.unwrap();
        } else {
            w.tokens.save_cloudflare_token(&api_token).await.unwrap();
        }
        let waiting = read.execute().await.unwrap();
        assert_eq!(
            (waiting.missing_tunnel, waiting.missing_token),
            (!tunnel_first, tunnel_first)
        );
        assert!(waiting.zones.is_empty());
        if tunnel_first {
            w.tokens.save_cloudflare_token(&api_token).await.unwrap();
        } else {
            w.tunnels.save(&token()).await.unwrap();
        }
        *w.api.fail_zones.lock().unwrap() = false;
        let ready = read.execute().await.unwrap();
        assert!(!ready.missing_tunnel && !ready.missing_token);
        assert_eq!(ready.zones[0].proposal, Some(SetupName::New(host(LAROS))));
        // Skipping after reading the proposal needs no mutation.
        assert!(w.api.records.lock().unwrap().is_empty());
        assert!(w.api.ingress.lock().unwrap().is_empty());
        assert!(w.publications.list().await.unwrap().is_empty());
        assert!(w.addresses.load().await.unwrap().is_none());
    }
}

#[tokio::test]
async fn proposes_published_then_manual_then_new_and_keeps_unsupported_zones() {
    let w = world();
    let published = host("home.example.com");
    w.publish()
        .execute(PublishRequest {
            hostname: published.clone(),
            route_id: None,
        })
        .await
        .unwrap();
    let long = "s".repeat(63);
    let unsupported = format!("{long}.{long}.{long}.{}.example.com", "s".repeat(42));
    *w.api.zones.lock().unwrap() = Some(vec![
        zone("z1", "example.com"),
        zone("z2", "manual.example.com"),
        zone("z3", "fresh.example.com"),
        zone("z4", &unsupported),
    ]);
    let service = "http://192.168.1.12:3000";
    w.api.ingress.lock().unwrap().extend([
        ("other.example.com".into(), service.into()),
        ("home.manual.example.com".into(), service.into()),
    ]);
    let read = setup(&w);
    let proposals = read.execute().await.unwrap().zones;
    assert_eq!(proposals[0].proposal, Some(SetupName::Published(published)));
    assert_eq!(
        proposals[1].proposal,
        Some(SetupName::HandMade {
            name: host("home.manual.example.com"),
            service: service.into()
        })
    );
    assert_eq!(
        proposals[2].proposal,
        Some(SetupName::New(host("laros.fresh.example.com")))
    );
    assert_eq!(proposals[3].zone, unsupported);
    assert!(proposals[3].proposal.is_none());
    *w.api.zones.lock().unwrap() = Some(Vec::new());
    let empty = read.execute().await.unwrap();
    assert!(!empty.missing_token && !empty.missing_tunnel && empty.zones.is_empty());
}

#[tokio::test]
async fn preview_uses_the_same_scope_for_installed_ids_and_neutral_samples() {
    let w = world();
    let id = "a".repeat(63);
    let worker = lar_domain::apps::InstalledApp {
        web_port: None,
        ..app("worker")
    };
    let preview = PreviewAppAddresses::new(
        Arc::new(Repo(vec![app(&id), worker])),
        w.routes.clone(),
        w.publications.clone(),
        3000,
    );
    let result = preview
        .execute(host("home.example.com"), host("example.com"))
        .await
        .unwrap();
    let scope =
        lar_domain::cloudflare::AppAddressScope::new(host("home.example.com"), host("example.com")).unwrap();
    assert_eq!(result[0].hostname, scope.app_hostname(&id).unwrap());
    assert!(!result[0].sample && result[1].sample);
    let empty = PreviewAppAddresses::new(
        Arc::new(Repo(Vec::new())),
        w.routes.clone(),
        w.publications.clone(),
        3000,
    );
    let examples = empty.execute(host(LAROS), host("example.com")).await.unwrap();
    assert_eq!(examples.len(), 3);
    assert!(examples.iter().all(|example| example.sample));
    let error = empty
        .execute(host("deep.lar.example.com"), host("example.com"))
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some("app_addresses_unsupported_domain"));
}

mod activation;
