//! Adapter: the release list of a GitHub repository.

use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::updates::{Release, ReleaseAsset, ReleaseFeed, UpdateRepo, Version, truncate_notes};
use serde::Deserialize;

use super::http::{client, read_limited};

/// Largest release list read: 30 releases with long notes fit well within it.
const MAX_BYTES: usize = 8 * 1024 * 1024;

/// Lists releases through `GET /repos/<repo>/releases?per_page=30`, without a token.
#[derive(Debug, Clone)]
pub struct GithubReleaseFeed {
    client: reqwest::Client,
    url: String,
}

impl GithubReleaseFeed {
    /// The real GitHub API.
    pub fn new(repo: &UpdateRepo) -> Result<Self, DomainError> {
        Self::with_api("https://api.github.com", repo)
    }

    /// Another API base, for tests.
    pub fn with_api(api: &str, repo: &UpdateRepo) -> Result<Self, DomainError> {
        Ok(Self {
            client: client(Duration::from_secs(60))?,
            url: format!("{api}/repos/{repo}/releases?per_page=30"),
        })
    }
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    published_at: Option<String>,
    html_url: String,
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

fn github(e: impl std::fmt::Display) -> DomainError {
    DomainError::external("github", e)
}

#[async_trait]
impl ReleaseFeed for GithubReleaseFeed {
    async fn releases(&self) -> Result<Vec<Release>, DomainError> {
        let res = self
            .client
            .get(&self.url)
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .send()
            .await
            .map_err(github)?;
        // 404: the repository has no releases yet, or it is private (anonymous
        // requests cannot see private repositories). Neither is an error for
        // the user: there is simply nothing to update to.
        if res.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(Vec::new());
        }
        if !res.status().is_success() {
            return Err(github(format!("GitHub answered {}", res.status())));
        }
        let body = read_limited(res, MAX_BYTES).await.map_err(github)?;
        let list: Vec<GhRelease> = serde_json::from_slice(&body).map_err(github)?;
        Ok(list.into_iter().filter_map(to_release).collect())
    }
}

/// Drafts and tags that are not `v<semver>` are left out.
fn to_release(r: GhRelease) -> Option<Release> {
    if r.draft {
        return None;
    }
    let version = r
        .tag_name
        .strip_prefix('v')
        .and_then(|v| Version::parse(v).ok())?;
    Some(Release {
        version,
        prerelease: r.prerelease,
        published_at: r.published_at,
        notes_url: r.html_url,
        notes: truncate_notes(r.body.as_deref().unwrap_or_default()),
        assets: r
            .assets
            .into_iter()
            .map(|a| ReleaseAsset {
                name: a.name,
                url: a.browser_download_url,
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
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
                get(|| async { (axum::http::StatusCode::FORBIDDEN, "rate limited") }),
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
}
