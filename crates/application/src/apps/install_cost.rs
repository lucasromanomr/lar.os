//! A separate estimate request never delays the editable install plan.

use lar_domain::DomainError;
use lar_domain::apps::{AppId, ImageRef, ImageStorage};
use lar_domain::store::{LAROS_STORE, StoreVerification, TransferEstimate};

use super::PlanInstall;

/// Information about this server at the moment the user opens the sheet.
#[derive(Debug, PartialEq, Eq)]
pub struct InstallCost {
    /// Server architecture in Docker notation.
    pub arch: String,
    /// A compressed transfer estimate only when the digest still matches.
    pub transfer: Option<TransferEstimate>,
    /// Free bytes on Docker's filesystem, separate from compressed transfer.
    pub free_bytes: Option<u64>,
}

impl PlanInstall {
    /// Inspect a reviewed image only. Outside sources never supply a registry target.
    pub async fn cost(&self, store_id: &AppId) -> Result<InstallCost, DomainError> {
        let app = self.rt.store_app(store_id)?;
        let catalog = &self.rt.catalog;
        let proof = catalog.verification(&app);
        let image = proof.map(|p| ImageRef::parse(&p.image));
        let storage = self.rt.images.storage(image.as_ref()).await;
        let arch = self.rt.defaults.arch.clone();
        let transfer = proof.and_then(|checked| {
            let snapshot = catalog.current()?;
            let known = snapshot
                .apps()
                .iter()
                .filter(|a| a.store_id == LAROS_STORE)
                .filter_map(|a| catalog.verification(a));
            estimate(checked, &arch, &storage, known)
        });
        Ok(InstallCost {
            arch,
            transfer,
            free_bytes: storage.free_bytes,
        })
    }
}

fn estimate<'a>(
    proof: &StoreVerification,
    arch: &str,
    storage: &ImageStorage,
    known: impl Iterator<Item = &'a StoreVerification>,
) -> Option<TransferEstimate> {
    if storage.registry_digest.as_deref()? != proof.index {
        return None;
    }
    let target = proof.platforms.get(arch)?;
    let configs = storage.local_configs.as_ref()?;
    Some(target.transfer(configs, known.filter_map(|image| image.platforms.get(arch))))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use lar_domain::store::PlatformCheck;

    #[test]
    fn missing_metadata_or_a_republished_tag_does_not_guess_bytes() {
        let proof = StoreVerification {
            image: "app:1".into(),
            index: "verified".into(),
            checked: "2026-12-12".into(),
            platforms: BTreeMap::from([(
                "arm64".into(),
                PlatformCheck {
                    manifest: "m".into(),
                    config: "c".into(),
                    layers: BTreeMap::from([("layer".into(), 10)]),
                    installed: None,
                    restored: None,
                },
            )]),
        };
        let cost = |arch: &str, storage: &ImageStorage| estimate(&proof, arch, storage, [&proof].into_iter());
        let mut storage = ImageStorage::default();
        assert_eq!(cost("arm64", &storage), None);
        storage.registry_digest = Some("verified".into());
        assert_eq!(cost("arm64", &storage), None);
        storage.local_configs = Some(Default::default());
        assert_eq!(cost("arm64", &storage).unwrap().download, 10);
        assert_eq!(cost("amd64", &storage), None);
        storage.registry_digest = Some("different".into());
        assert_eq!(cost("arm64", &storage), None);
    }
}
