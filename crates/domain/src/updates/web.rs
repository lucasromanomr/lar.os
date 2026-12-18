//! Web-only revisions attached to a server release.

use async_trait::async_trait;

use super::{PackageRef, Release, Version};
use crate::DomainError;

/// Highest complete interface package for this exact server release.
pub fn web_offer(release: &Release, current: &Version, installed: u32) -> Option<(u32, PackageRef)> {
    if &release.version != current {
        return None;
    }
    let prefix = format!("lar-{current}-web.");
    release
        .assets
        .iter()
        .filter_map(|asset| {
            let text = asset.name.strip_prefix(&prefix)?.strip_suffix(".tar.gz")?;
            let revision: u32 = text.parse().ok()?;
            if revision <= installed || revision.to_string() != text {
                return None;
            }
            let package = PackageRef::for_release(release, &format!("web.{revision}")).ok()?;
            Some((revision, package))
        })
        .max_by_key(|(revision, _)| *revision)
}

/// Installs a verified interface without touching the running binary.
#[async_trait]
pub trait WebInstaller: Send + Sync {
    /// Zero is the interface that shipped with this server.
    async fn revision(&self) -> Result<u32, DomainError>;
    /// Downloads and verifies one revision before exchanging the live directory.
    async fn install(&self, revision: u32, package: &PackageRef) -> Result<(), DomainError>;
    /// Restores the original interface locally.
    async fn restore(&self) -> Result<(), DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::updates::{ReleaseAsset, release::tests::release};

    #[test]
    fn needs_a_newer_numeric_pair_for_the_running_version() {
        let mut r = release("v1.0.0", false);
        for n in ["0", "2", "10", "011", "12", "13", "4294967296"] {
            for suffix in ["", ".sha256"] {
                if n == "12" && !suffix.is_empty() {
                    continue;
                }
                let name = format!("lar-1.0.0-web.{n}.tar.gz{suffix}");
                let scheme = if n == "13" { "http" } else { "https" };
                r.assets.push(ReleaseAsset {
                    url: format!("{scheme}://example.test/{name}"),
                    name,
                });
            }
        }
        assert_eq!(web_offer(&r, &r.version, 0).unwrap().0, 10);
        assert!(web_offer(&r, &r.version, 10).is_none());
        assert!(web_offer(&r, &Version::parse("1.0.0-beta.1").unwrap(), 0).is_none());
    }
}
