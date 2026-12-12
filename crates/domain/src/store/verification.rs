//! A dated observation of a specific release, never a promise about a moving tag.

use std::collections::{BTreeMap, BTreeSet};

/// The reviewed multi-architecture image and evidence for its individual manifests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreVerification {
    /// Image reference written in the reviewed recipe.
    pub image: String,
    /// Digest of the multi-platform image index.
    pub index: String,
    /// Date the index and manifests were read, in UTC.
    pub checked: String,
    /// Independent records by Docker architecture.
    pub platforms: BTreeMap<String, PlatformCheck>,
}

/// A single Linux platform, including the metadata needed to recognize cached layers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformCheck {
    /// Immutable platform manifest digest.
    pub manifest: String,
    /// Image configuration digest, exposed locally as the Docker image id.
    pub config: String,
    /// Compressed bytes keyed by content digest. A layer is only transferred once.
    pub layers: BTreeMap<String, u64>,
    /// Date of an actual installation and successful page check.
    pub installed: Option<String>,
    /// Date of a verified application restore, independent of installation.
    pub restored: Option<String>,
}

/// Image layer transfer estimate, separate from the unpacked footprint.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TransferEstimate {
    /// Compressed bytes to download.
    pub download: u64,
    /// Compressed bytes known to exist in the local image store.
    pub cached: u64,
}

impl PlatformCheck {
    /// Deduct only layers of known, locally present configurations. Images
    /// outside the reviewed set may share more layers, so this is an estimate.
    pub fn transfer<'a>(
        &self,
        configs: &BTreeSet<String>,
        known: impl Iterator<Item = &'a PlatformCheck>,
    ) -> TransferEstimate {
        let cached: BTreeSet<_> = known
            .filter(|image| configs.contains(&image.config))
            .flat_map(|image| image.layers.keys())
            .collect();
        let mut estimate = TransferEstimate::default();
        for (id, size) in &self.layers {
            if cached.contains(id) {
                estimate.cached = estimate.cached.saturating_add(*size);
            } else {
                estimate.download = estimate.download.saturating_add(*size);
            }
        }
        estimate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimates_missing_shared_and_fully_cached_images() {
        let app = PlatformCheck {
            manifest: "v1".into(),
            config: "app".into(),
            layers: BTreeMap::from([("base".into(), 100), ("app".into(), 50)]),
            installed: None,
            restored: None,
        };
        let other = PlatformCheck {
            config: "other".into(),
            layers: BTreeMap::from([("base".into(), 100), ("extra".into(), 10)]),
            ..app.clone()
        };
        let cost = |config: &str| app.transfer(&BTreeSet::from([config.into()]), [&app, &other].into_iter());
        assert_eq!(
            cost("unknown"),
            TransferEstimate {
                download: 150,
                cached: 0
            }
        );
        assert_eq!(
            cost("other"),
            TransferEstimate {
                download: 50,
                cached: 100
            }
        );
        assert_eq!(
            cost("app"),
            TransferEstimate {
                download: 0,
                cached: 150
            }
        );
    }
}
