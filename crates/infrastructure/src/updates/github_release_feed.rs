//! Adapter: the release list of a GitHub repository.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::updates::{
    Release, ReleaseAsset, ReleaseFeed, UpdateError, UpdateRepo, Version, truncate_notes,
};
use reqwest::StatusCode;
use reqwest::header::{ACCEPT, ETAG, HeaderValue, IF_NONE_MATCH};
use serde::Deserialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::github_rate_limit::retry_at;
use super::http::{client, read_limited};

/// Largest release list read: 30 releases with long notes fit well within it.
const MAX_BYTES: usize = 8 * 1024 * 1024;

/// Lists releases through `GET /repos/<repo>/releases?per_page=30`, without a token.
#[derive(Debug, Clone)]
pub struct GithubReleaseFeed {
    client: reqwest::Client,
    url: String,
    state: Arc<Mutex<FeedState>>,
}

#[derive(Debug, Default)]
struct FeedState {
    cached: Option<Arc<CachedReleases>>,
    retry_at: Option<OffsetDateTime>,
}

#[derive(Debug)]
struct CachedReleases {
    etag: Option<HeaderValue>,
    releases: Vec<Release>,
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
            state: Arc::default(),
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
        let cached = {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(retry_at) = state.retry_at.filter(|at| *at > OffsetDateTime::now_utc()) {
                return Err(rate_limited(retry_at));
            }
            state.cached.clone()
        };
        let mut request = self
            .client
            .get(&self.url)
            .header(ACCEPT, "application/vnd.github+json");
        let etag = cached.as_ref().and_then(|entry| entry.etag.as_ref());
        if let Some(etag) = etag {
            request = request.header(IF_NONE_MATCH, etag);
        }
        let res = request.send().await.map_err(github)?;
        if res.status() == StatusCode::NOT_MODIFIED
            && etag.is_some()
            && let Some(entry) = cached
        {
            // Reuse the snapshot that supplied this request's validator.
            return Ok(entry.releases.clone());
        }
        if let Some(at) = retry_at(res.status(), res.headers(), OffsetDateTime::now_utc()) {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let at = state.retry_at.map_or(at, |old| old.max(at));
            state.retry_at = Some(at);
            return Err(rate_limited(at));
        }
        // 404: the repository has no releases yet, or it is private (anonymous
        // requests cannot see private repositories). Neither is an error for
        // the user: there is simply nothing to update to.
        if res.status() == StatusCode::NOT_FOUND {
            return Ok(Vec::new());
        }
        if !res.status().is_success() {
            return Err(github(format!("GitHub answered {}", res.status())));
        }
        let etag = res.headers().get(ETAG).cloned();
        let body = read_limited(res, MAX_BYTES).await.map_err(github)?;
        let list: Vec<GhRelease> = serde_json::from_slice(&body).map_err(github)?;
        let releases: Vec<_> = list.into_iter().filter_map(to_release).collect();
        let entry = Arc::new(CachedReleases {
            etag,
            releases: releases.clone(),
        });
        self.state.lock().unwrap_or_else(|e| e.into_inner()).cached = Some(entry);
        Ok(releases)
    }
}

fn rate_limited(at: OffsetDateTime) -> DomainError {
    match at.format(&Rfc3339) {
        Ok(at) => UpdateError::rate_limited(at),
        Err(e) => github(e),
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
#[path = "github_release_feed_tests.rs"]
mod tests;
