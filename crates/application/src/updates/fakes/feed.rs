//! Release feed fake and its published release fixtures.

use std::sync::Mutex;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::updates::{Release, ReleaseAsset, ReleaseFeed, UpdateError, Version};

pub(super) const ARCH: &str = "aarch64";

pub(super) fn release(tag: &str, prerelease: bool) -> Option<Release> {
    let version = Version::parse(tag).ok()?;
    let assets = ["", ".sha256"]
        .iter()
        .map(|ext| {
            let name = format!("lar-{version}-{ARCH}.tar.gz{ext}");
            ReleaseAsset {
                url: format!("https://dl.test/{name}"),
                name,
            }
        })
        .collect();
    Some(Release {
        version,
        prerelease,
        published_at: Some("2026-12-01T10:00:00Z".into()),
        notes_url: format!("https://dl.test/{tag}"),
        notes: "Fixes".into(),
        assets,
    })
}

pub struct Feed(Mutex<Result<Vec<Release>, Option<&'static str>>>);

impl Default for Feed {
    fn default() -> Self {
        Self(Mutex::new(Err(None)))
    }
}

impl Feed {
    /// Lists these tags; ones that are not versions are dropped, as the real feed does.
    pub fn set(&self, tags: &[(&str, bool)]) {
        *self.0.lock().unwrap() = Ok(tags.iter().filter_map(|(t, p)| release(t, *p)).collect());
    }
    pub fn fail(&self) {
        *self.0.lock().unwrap() = Err(None);
    }
    pub fn limit(&self, retry_at: &'static str) {
        *self.0.lock().unwrap() = Err(Some(retry_at));
    }
}

#[async_trait]
impl ReleaseFeed for Feed {
    async fn releases(&self) -> Result<Vec<Release>, DomainError> {
        self.0.lock().unwrap().clone().map_err(|at| match at {
            Some(at) => UpdateError::rate_limited(at),
            None => DomainError::external("github", "connection refused"),
        })
    }
}
