//! Reviewed manifest identities and test dates, independent of the evolving recipes.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use lar_domain::apps::ComposeDigest;
use lar_domain::store::{LAROS_STORE, PlatformCheck, StoreApp, StoreVerification};
use serde::Deserialize;

#[derive(Deserialize)]
struct Observation {
    version: String,
    recipe: String,
    port: u16,
    image: String,
    index: String,
    checked: String,
    platforms: BTreeMap<String, Manifest>,
}

#[derive(Deserialize)]
struct Manifest {
    manifest: String,
    config: String,
    layers: BTreeMap<String, u64>,
    installed: Option<String>,
    restored: Option<String>,
}

impl From<Manifest> for PlatformCheck {
    fn from(m: Manifest) -> Self {
        Self {
            manifest: m.manifest,
            config: m.config,
            layers: m.layers,
            installed: m.installed,
            restored: m.restored,
        }
    }
}

struct Entry {
    version: String,
    recipe: String,
    port: u16,
    proof: StoreVerification,
}

fn records() -> &'static BTreeMap<String, Entry> {
    static RECORDS: OnceLock<BTreeMap<String, Entry>> = OnceLock::new();
    RECORDS.get_or_init(|| {
        let records: BTreeMap<String, Observation> =
            serde_json::from_str(include_str!("selection-evidence.json")).unwrap_or_default();
        records
            .into_iter()
            .map(|(key, r)| {
                let proof = StoreVerification {
                    image: r.image,
                    index: r.index,
                    checked: r.checked,
                    platforms: r
                        .platforms
                        .into_iter()
                        .map(|(arch, m)| (arch, m.into()))
                        .collect(),
                };
                (
                    key,
                    Entry {
                        version: r.version,
                        recipe: r.recipe,
                        port: r.port,
                        proof,
                    },
                )
            })
            .collect()
    })
}

/// Refuse dates and sizes for an edited recipe or a same-name outside store.
pub(super) fn lookup(app: &StoreApp) -> Option<&'static StoreVerification> {
    if app.store_id != LAROS_STORE || app.id.as_str().strip_prefix("laros--")? != app.main_service {
        return None;
    }
    let entry = records().get(&app.main_service)?;
    (entry.version == app.version
        && Some(entry.port) == app.web_port
        && entry.recipe.strip_prefix("sha256:")? == ComposeDigest::of(&app.compose).as_str())
    .then_some(&entry.proof)
}

#[cfg(test)]
mod tests {
    use super::super::selection::apps;
    use super::*;
    use lar_domain::apps::{ComposeFile, InstallDefaults};

    #[test]
    fn every_review_matches_the_exact_image_and_recipe() {
        let apps = apps().unwrap();
        assert_eq!(records().len(), 5);
        for key in records().keys() {
            let mut app = apps.iter().find(|a| &a.main_service == key).unwrap().clone();
            let proof = lookup(&app).unwrap_or_else(|| panic!("refresh evidence for {}", app.id));
            let defaults = InstallDefaults {
                arch: "amd64".into(),
                puid: 1000,
                pgid: 1000,
                tz: "UTC".into(),
                files_root: "/srv".into(),
            };
            let file =
                ComposeFile::render(&app.compose, &defaults.store_render(&app.id, BTreeMap::new())).unwrap();
            let images = file.images();
            assert_eq!(images.len(), 1);
            assert_eq!(images[0].1.to_string(), proof.image);
            let digest = |s: &str| {
                s.strip_prefix("sha256:")
                    .is_some_and(|hex| ComposeDigest::parse(hex).is_some())
            };
            assert!(digest(&proof.index));
            for arch in ["amd64", "arm64"] {
                let platform = &proof.platforms[arch];
                assert!(digest(&platform.manifest) && digest(&platform.config));
                assert!(!platform.layers.is_empty());
                assert!(platform.layers.iter().all(|(id, size)| digest(id) && *size > 0));
                assert!(
                    platform
                        .installed
                        .as_ref()
                        .is_none_or(|date| date <= &proof.checked)
                );
            }
            let original = app.clone();
            app.compose = app.compose.replace(&proof.image, "other:latest");
            assert!(lookup(&app).is_none());
            app = original;
            app.store_id = "outside".into();
            assert!(lookup(&app).is_none());
        }
    }
}
