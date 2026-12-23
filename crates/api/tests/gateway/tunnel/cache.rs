//! Checks invalidation and concurrent rebuilds through the gateway.

use super::*;
use lar_domain::apps::AppId;
use lar_domain::cloudflare::{AppAddressChange, AppAddressNames};

const TV: &str = "tv.example.com";

async fn change(f: &Fixture, change: AppAddressChange) {
    f.names
        .change(&AppId::parse("notes").unwrap(), &change, None, 3000)
        .await
        .unwrap();
}

async fn request(f: &Fixture, host: &str) -> axum::response::Response {
    f.request(visit("GET", host, "/")).await
}

#[tokio::test]
async fn the_next_request_observes_rename_disable_and_uninstall() {
    let f = Fixture::new().await;
    start(&f, APP, "/", None).await;

    change(&f, AppAddressChange::Label(Some("tv".into()))).await;
    assert_eq!(request(&f, APP).await.status(), StatusCode::NOT_FOUND);
    start(&f, TV, "/", None).await;

    change(&f, AppAddressChange::Enabled(false)).await;
    assert_eq!(request(&f, TV).await.status(), StatusCode::NOT_FOUND);
    change(&f, AppAddressChange::Enabled(true)).await;
    start(&f, TV, "/", None).await;

    f.uninstall(&AppId::parse("notes").unwrap()).await;
    assert_eq!(request(&f, TV).await.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn unchanged_requests_reuse_the_snapshot_but_revision_errors_fail_closed() {
    let f = Fixture::new().await;
    assert_eq!(f.names.snapshot_count(), 0);
    start(&f, APP, "/", None).await;
    assert_eq!(f.names.snapshot_count(), 1);
    start(&f, APP, "/", None).await;
    assert_eq!(f.names.snapshot_count(), 1);

    f.names.fail_revision();
    let response = request(&f, APP).await;
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(cookies(&response).is_empty());
    assert_eq!(f.names.snapshot_count(), 1);
}

#[tokio::test]
async fn a_late_snapshot_does_not_replace_or_serve_over_a_newer_view() {
    let f = Fixture::new().await;
    let pause = f.names.pause_next_snapshot();
    let newer = async {
        pause.captured.notified().await;
        change(&f, AppAddressChange::Label(Some("tv".into()))).await;
        let response = request(&f, TV).await;
        pause.resume.notify_one();
        response
    };
    let (old, new) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(request(&f, APP), newer)
    })
    .await
    .unwrap();
    assert_eq!(new.status(), StatusCode::FOUND);
    assert_eq!(old.status(), StatusCode::NOT_FOUND);

    let count = f.names.snapshot_count();
    start(&f, TV, "/", None).await;
    assert_eq!(request(&f, APP).await.status(), StatusCode::NOT_FOUND);
    assert_eq!(f.names.snapshot_count(), count);
}
