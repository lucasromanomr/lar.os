//! A retained publication cannot transfer a removed route to another app.

use super::*;
use lar_domain::apps::AppId;

#[tokio::test]
async fn removed_publications_cannot_reach_a_reused_port_or_fall_back_to_laros() {
    let laros = "lar.apps.example.com";
    let app = "notes-lar.apps.example.com";
    let outside = "app.example.com";
    let f = Fixture::with_scope(laros, "apps.example.com").await;
    let upstream = fixture::spawn_echo().await;
    for name in [app, outside] {
        f.h.route(name, upstream, false).await;
        let route =
            f.h.routes
                .list()
                .await
                .unwrap()
                .into_iter()
                .find(|r| r.hostname == host(name))
                .unwrap();
        f.publications
            .0
            .lock()
            .unwrap()
            .push(fixture::publication(name, Some(route.id)));
        f.names.bump_revision();
        assert_eq!(f.request(visit("GET", name, "/")).await.status(), StatusCode::OK);

        f.h.routes
            .update(
                route.id,
                RouteChange {
                    enabled: Some(false),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        f.names.bump_revision();
        assert_eq!(
            f.request(visit("GET", name, "/")).await.status(),
            StatusCode::NOT_FOUND
        );

        f.h.routes.delete(route.id).await.unwrap();
        f.names.bump_revision();
    }
    f.uninstall(&AppId::parse("notes").unwrap()).await;
    f.install("notes", upstream.port()).await;
    f.install("replacement", upstream.port()).await;
    f.names.bump_revision();

    for off in [false, true] {
        f.set_addresses_off(off);
        for name in [app, outside] {
            let res = f.request(visit("GET", name, "/")).await;
            assert_eq!(res.status(), StatusCode::NOT_FOUND, "{name}");
            let proof = f
                .request(visit("GET", name, "/.well-known/acme-challenge/pending-proof"))
                .await;
            assert_eq!(text(proof).await, "acme proof");
        }
        assert_eq!(
            text(f.request(visit("GET", laros, "/")).await).await,
            "lar web at lar.apps.example.com"
        );
    }

    // A new route on the name is an explicit choice and answers again.
    f.h.route(outside, upstream, false).await;
    f.names.bump_revision();
    for off in [false, true] {
        f.set_addresses_off(off);
        let res = f.request(visit("GET", outside, "/")).await;
        assert_eq!(res.status(), StatusCode::OK);
    }
}
