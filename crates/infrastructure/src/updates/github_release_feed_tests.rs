//! HTTP behavior of the GitHub release feed.

use axum::Router;
use axum::http::HeaderMap;
use axum::routing::get;
use serde_json::json;

use super::*;

async fn serve(app: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await });
    format!("http://{addr}")
}

fn repo() -> UpdateRepo {
    UpdateRepo::parse("owner/lar").unwrap().unwrap()
}

#[tokio::test]
async fn lists_published_semver_releases() {
    let list = json!([
        { "tag_name": "v0.3.0-beta.1", "draft": false, "prerelease": true, "published_at": "2026-12-02T00:00:00Z",
          "html_url": "https://gh.test/r/2", "body": "Beta", "assets": [] },
        { "tag_name": "v0.4.0", "draft": true, "prerelease": false, "published_at": null,
          "html_url": "https://gh.test/r/3", "body": null, "assets": [] },
        { "tag_name": "nightly", "draft": false, "prerelease": true, "published_at": null,
          "html_url": "https://gh.test/r/4", "body": null, "assets": [] },
        { "tag_name": "v0.2.0", "draft": false, "prerelease": false, "published_at": "2026-12-01T00:00:00Z",
          "html_url": "https://gh.test/r/1", "body": "Notes",
          "assets": [{ "name": "lar-0.2.0-aarch64.tar.gz", "browser_download_url": "https://gh.test/a" }] },
    ]);
    let app = Router::new().route(
        "/repos/owner/lar/releases",
        get(move |headers: HeaderMap| {
            let list = list.clone();
            async move {
                assert_eq!(headers["user-agent"], "LarOS-updater");
                assert_eq!(headers["accept"], "application/vnd.github+json");
                axum::Json(list)
            }
        }),
    );
    let feed = GithubReleaseFeed::with_api(&serve(app).await, &repo()).unwrap();
    let releases = feed.releases().await.unwrap();
    let tags: Vec<String> = releases.iter().map(|r| r.version.to_string()).collect();
    assert_eq!(tags, ["0.3.0-beta.1", "0.2.0"]);
    assert!(releases[0].prerelease);
    assert_eq!(releases[1].notes, "Notes");
    assert_eq!(releases[1].assets[0].url, "https://gh.test/a");
    assert_eq!(releases[1].published_at.as_deref(), Some("2026-12-01T00:00:00Z"));
}

#[tokio::test]
async fn a_missing_or_private_repository_has_no_releases() {
    let base = serve(Router::new()).await;
    let releases = GithubReleaseFeed::with_api(&base, &repo())
        .unwrap()
        .releases()
        .await
        .unwrap();
    assert!(releases.is_empty());
}

#[tokio::test]
async fn errors_and_odd_answers_are_external() {
    let app = Router::new()
        .route(
            "/repos/owner/lar/releases",
            get(|| async { (axum::http::StatusCode::FORBIDDEN, "forbidden") }),
        )
        .route("/repos/other/lar/releases", get(|| async { "<html>" }));
    let base = serve(app).await;
    let err = GithubReleaseFeed::with_api(&base, &repo())
        .unwrap()
        .releases()
        .await
        .unwrap_err();
    assert!(
        matches!(err, DomainError::External { what: "github", .. }),
        "{err:?}"
    );
    assert_eq!(err.to_string(), "github failed: GitHub answered 403 Forbidden");
    let other = UpdateRepo::parse("other/lar").unwrap().unwrap();
    let err = GithubReleaseFeed::with_api(&base, &other)
        .unwrap()
        .releases()
        .await
        .unwrap_err();
    assert!(matches!(err, DomainError::External { .. }), "{err:?}");
    let err = GithubReleaseFeed::with_api("http://127.0.0.1:1", &repo())
        .unwrap()
        .releases()
        .await
        .unwrap_err();
    assert!(matches!(err, DomainError::External { .. }), "{err:?}");
}

#[tokio::test]
async fn conditional_requests_reuse_the_list_across_feed_clones() {
    use axum::response::IntoResponse;
    use reqwest::header::IF_NONE_MATCH;

    let app = Router::new().route(
        "/repos/owner/lar/releases",
        get(|headers: HeaderMap| async move {
            if let Some(etag) = headers.get(IF_NONE_MATCH) {
                assert_eq!(etag, "W/\"a-release-list\"");
                return StatusCode::NOT_MODIFIED.into_response();
            }
            let list = json!([{"tag_name": "v0.2.0", "html_url": "https://gh.test/release"}]);
            ([(ETAG, "W/\"a-release-list\"")], axum::Json(list)).into_response()
        }),
    );
    let feed = GithubReleaseFeed::with_api(&serve(app).await, &repo()).unwrap();
    assert_eq!(feed.releases().await.unwrap()[0].version.to_string(), "0.2.0");
    assert_eq!(
        feed.clone().releases().await.unwrap()[0].version.to_string(),
        "0.2.0"
    );
}

#[tokio::test]
async fn exhausted_quota_reports_the_reset_and_backs_off() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let calls = Arc::new(AtomicUsize::new(0));
    let requests = calls.clone();
    let app = Router::new().route(
        "/repos/owner/lar/releases",
        get(move || {
            requests.fetch_add(1, Ordering::Relaxed);
            async {
                (
                    StatusCode::FORBIDDEN,
                    [
                        ("x-ratelimit-remaining", "0"),
                        ("x-ratelimit-reset", "4102444800"),
                    ],
                )
            }
        }),
    );
    let feed = GithubReleaseFeed::with_api(&serve(app).await, &repo()).unwrap();
    for _ in 0..2 {
        let error = feed.releases().await.unwrap_err();
        assert_eq!(error.code(), Some("update_rate_limited"));
        assert_eq!(error.param("retryAt"), Some("2100-01-01T00:00:00Z"));
    }
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}
