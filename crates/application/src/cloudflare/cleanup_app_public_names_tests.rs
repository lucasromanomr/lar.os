//! App removal through the real job and fake route and Cloudflare stores.

use std::sync::Arc;

use lar_domain::apps::{AppId, AppPublicNames, JobLogLevel, JobPhase};
use lar_domain::cloudflare::{PublicationStore, TunnelStore};
use lar_domain::gateway::RouteRepository;

use super::CleanupAppPublicNames;
use super::publish::{PublishRequest, tests::world};
use super::unpublish::tests::unpublish;
use crate::apps::{
    RemoveApp,
    fakes::{World, installed_store_app},
};
use crate::gateway::fake::new_route;

#[tokio::test]
async fn remove_job_deletes_all_app_routes_and_keeps_failed_publications_for_retry() {
    for mode in ["connected", "provider error", "credential error", "disconnected"] {
        let w = world();
        let app = World::new(vec![]);
        app.install(
            installed_store_app("web"),
            "services:\n  web:\n    image: nginx:1\n",
        );
        let mut route = new_route("web.example.com");
        route.app_id = Some("web".into());
        let route = w.routes.insert(route).await.unwrap();
        let p = w
            .publish()
            .execute(PublishRequest {
                hostname: route.hostname.clone(),
                route_id: Some(route.id),
            })
            .await
            .unwrap();
        assert!(!p.created_route);
        let alias = w
            .publish()
            .execute(PublishRequest {
                hostname: super::publish::tests::host("alias.example.com"),
                route_id: Some(route.id),
            })
            .await
            .unwrap();
        assert!(alias.created_route);
        let unrelated = w.routes.insert(new_route("manual.example.com")).await.unwrap();

        match mode {
            "provider error" => *w.api.fail_dns_delete.lock().unwrap() = true,
            "credential error" => *w.tokens.1.lock().unwrap() = true,
            "disconnected" => {
                *w.tokens.0.lock().unwrap() = None;
                w.tunnels.clear().await.unwrap();
            }
            _ => {}
        }
        let rt = app.runtime();
        let ticket = RemoveApp::new(rt.clone())
            .with_public_names(Arc::new(CleanupAppPublicNames::new(unpublish(&w))))
            .execute(&AppId::parse("web").unwrap(), false)
            .await
            .unwrap();
        app.settle().await;

        let (job, lines) = rt.board.log_since(ticket.job_id, 0).unwrap();
        assert_eq!(job.phase, JobPhase::Done, "{mode}");
        assert!(app.saved("web").is_none());
        assert_eq!(w.routes.list().await.unwrap(), [unrelated]);
        let pending = mode != "connected";
        let count = if pending { 2 } else { 0 };
        assert_eq!(w.publications.list().await.unwrap().len(), count);
        assert_eq!(w.api.record_names().len(), count);
        assert_eq!(
            lines.iter().any(|line| {
                line.level == JobLogLevel::Warn
                    && line.text.contains("web.example.com")
                    && line.text.contains("Settings, Remote access, Public names")
            }),
            pending
        );

        if mode == "provider error" {
            *w.api.fail_dns_delete.lock().unwrap() = false;
            unpublish(&w).execute(p.id).await.unwrap();
            unpublish(&w).execute(alias.id).await.unwrap();
            assert!(w.api.record_names().is_empty());
        }
    }
}

#[tokio::test]
async fn local_routes_are_removed_while_the_tunnel_lock_is_held() {
    let w = world();
    let mut route = new_route("web.example.com");
    route.app_id = Some("web".into());
    let route = w.routes.insert(route).await.unwrap();
    let p = w
        .publish()
        .execute(PublishRequest {
            hostname: route.hostname.clone(),
            route_id: Some(route.id),
        })
        .await
        .unwrap();
    let turn = w.lock.acquire().await;
    let cleanup = CleanupAppPublicNames::new(unpublish(&w));
    let id = AppId::parse("web").unwrap();
    let mut removal = std::pin::pin!(cleanup.remove(&id));
    assert!(futures_util::poll!(&mut removal).is_pending());

    assert!(w.routes.list().await.unwrap().is_empty());
    assert_eq!(w.publications.list().await.unwrap(), [p]);
    assert_eq!(w.api.record_names(), ["web.example.com"]);
    drop(turn);
    assert!(removal.await.unwrap().is_empty());
}

#[tokio::test]
async fn the_active_laros_publication_is_preserved_even_if_it_claims_an_app_route() {
    use lar_domain::cloudflare::{AppAddressScope, AppAddressSettings, AppAddressStore};

    let w = world();
    let mut route = new_route("lar.example.com");
    route.app_id = Some("web".into());
    let route = w.routes.insert(route).await.unwrap();
    let publication = w
        .publish()
        .execute(PublishRequest {
            hostname: route.hostname,
            route_id: Some(route.id),
        })
        .await
        .unwrap();
    w.addresses
        .save(&AppAddressSettings {
            scope: AppAddressScope::new(
                publication.hostname.clone(),
                super::publish::tests::host("example.com"),
            )
            .unwrap(),
            zone_id: publication.zone_id.clone(),
            tunnel_id: super::fake::ID.into(),
            origin: "http://127.0.0.1:3000".into(),
            dns_record_id: None,
            created_ingress: false,
            auto_new_apps: true,
        })
        .await
        .unwrap();

    let cleanup = CleanupAppPublicNames::new(unpublish(&w));
    let pending = cleanup.remove(&AppId::parse("web").unwrap()).await.unwrap();
    assert!(pending.is_empty());
    assert_eq!(w.publications.list().await.unwrap(), [publication]);
    assert_eq!(w.api.record_names(), ["lar.example.com"]);
    assert_eq!(w.api.ingress.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_failed_route_delete_fails_the_job_before_the_installed_app_is_deleted() {
    let w = world();
    let app = World::new(vec![]);
    let installed = installed_store_app("web");
    app.install(installed.clone(), "services:\n  web:\n    image: nginx:1\n");
    let mut route = new_route("web.example.com");
    route.app_id = Some("web".into());
    let route = w.routes.insert(route).await.unwrap();
    *w.routes.fail_delete.lock().unwrap() = Some(route.id);

    let rt = app.runtime();
    let ticket = RemoveApp::new(rt.clone())
        .with_public_names(Arc::new(CleanupAppPublicNames::new(unpublish(&w))))
        .execute(&installed.id, false)
        .await
        .unwrap();
    app.settle().await;

    let (job, log) = rt.board.log_since(ticket.job_id, 0).unwrap();
    assert_eq!(job.phase, JobPhase::Failed);
    assert!(
        log.iter()
            .any(|line| line.level == JobLogLevel::Error && line.text.contains("route store"))
    );
    assert!(app.saved("web").is_some());
    assert_eq!(w.routes.list().await.unwrap(), [route]);
}
