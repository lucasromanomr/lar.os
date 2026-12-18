//! Release fixtures for full and web-only updates.

use std::sync::Mutex;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::updates::{Release, ReleaseAsset, ReleaseFeed, Version};

#[derive(Default)]
pub(crate) struct Feed {
    pub(crate) error: Mutex<Option<DomainError>>,
    web_only: bool,
}

impl Feed {
    pub(super) fn new(web_only: bool) -> Self {
        Self {
            web_only,
            ..Self::default()
        }
    }
}

fn release(tag: &str, prerelease: bool) -> Release {
    let version = Version::parse(tag).unwrap();
    let assets = ["", ".sha256"]
        .map(|ext| format!("lar-{version}-aarch64.tar.gz{ext}"))
        .map(|name| ReleaseAsset {
            url: format!("https://dl.test/{name}"),
            name,
        })
        .to_vec();
    Release {
        version,
        prerelease,
        published_at: Some("2026-12-01T10:00:00Z".into()),
        notes_url: format!("https://github.test/{tag}"),
        notes: "## Fixes\n- faster".into(),
        assets,
    }
}

#[async_trait]
impl ReleaseFeed for Feed {
    async fn releases(&self) -> Result<Vec<Release>, DomainError> {
        if let Some(error) = self.error.lock().unwrap().take() {
            return Err(error);
        }
        if self.web_only {
            let mut current = release("0.1.0", false);
            current.assets.extend(["", ".sha256"].map(|suffix| {
                let name = format!("lar-0.1.0-web.3.tar.gz{suffix}");
                ReleaseAsset {
                    url: format!("https://dl.test/{name}"),
                    name,
                }
            }));
            return Ok(vec![current]);
        }
        Ok(vec![release("0.2.0", false), release("0.3.0-beta.1", true)])
    }
}
