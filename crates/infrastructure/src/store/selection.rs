//! The local catalog. Only the built-in recipes supply images, ports and mounts.
//! Keep bilingual store copy separate from execution settings.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use lar_domain::DomainError;
use lar_domain::store::{AppId, LAROS_STORE, LocalizedText, StoreApp};
use serde::Deserialize;

#[derive(Deserialize)]
struct Listing {
    tagline: [String; 2],
    description: [String; 2],
    notes: [String; 2],
}

fn localized([en, pt_br]: [String; 2]) -> LocalizedText {
    LocalizedText {
        en,
        pt_br: Some(pt_br),
    }
}

/// Only trusted recipes can declare a local HTTP readiness check.
#[derive(Clone, Deserialize)]
pub(crate) struct Readiness {
    /// Container-side TCP port on the main service.
    pub target: u16,
    /// Explicit relative redirects accepted without following them.
    pub redirects: Vec<String>,
}

#[derive(Deserialize)]
struct Recipe {
    readiness: Readiness,
    name: String,
    developer: String,
    category: String,
    version: String,
    port: u16,
    compose: String,
}

const RECIPES: &str = include_str!("selection.yaml");

/// Resolve readiness rules by the reserved service key. No third-party URLs are read.
pub(crate) fn readiness(service: &str) -> Option<&'static Readiness> {
    static CHECKS: OnceLock<BTreeMap<String, Readiness>> = OnceLock::new();
    CHECKS
        .get_or_init(|| {
            let recipes: BTreeMap<String, Recipe> = serde_saphyr::from_str(RECIPES).unwrap_or_default();
            recipes
                .into_iter()
                .map(|(service, recipe)| (service, recipe.readiness))
                .collect()
        })
        .get(service)
}

/// Resolve the five packaged listings once when the aggregate cache is created.
pub(super) fn apps() -> Result<Vec<StoreApp>, DomainError> {
    const COPY: &str = include_str!("../../../../web/src/i18n/store-selection.json");
    let mut copy: BTreeMap<String, Listing> =
        serde_json::from_str(COPY).map_err(|err| DomainError::external("LarOS store copy", err))?;
    let recipes: BTreeMap<String, Recipe> =
        serde_saphyr::from_str(RECIPES).map_err(|err| DomainError::external("LarOS store recipes", err))?;
    recipes
        .into_iter()
        .map(|(key, recipe)| {
            let listing = copy
                .remove(&key)
                .ok_or_else(|| DomainError::Invalid(format!("missing store listing for {key}")))?;
            let asset = format!("/images/store/{key}");
            Ok(StoreApp {
                id: AppId::parse(&format!("laros--{key}"))?,
                store_id: LAROS_STORE.to_owned(),
                source_app_id: None,
                name: recipe.name,
                tagline: localized(listing.tagline),
                description: localized(listing.description),
                notes: localized(listing.notes),
                release_notes: LocalizedText::default(),
                category: recipe.category,
                developer: recipe.developer,
                author: "LarOS".to_owned(),
                icon: format!("{asset}.png"),
                thumbnail: Some(format!("{asset}.webp")),
                screenshots: vec![format!("{asset}.webp"), format!("{asset}-2.webp")],
                architectures: vec!["amd64".to_owned(), "arm64".to_owned()],
                main_service: key,
                web_port: Some(recipe.port),
                web_path: "/".to_owned(),
                web_scheme: Default::default(),
                version: recipe.version,
                updated_at: None,
                compose: recipe.compose,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use lar_domain::apps::{ComposeFile, InstallDefaults};

    #[test]
    fn selection_renders_on_both_platforms_without_host_access_or_unresolved_variables() {
        let apps = apps().unwrap();
        assert_eq!(apps.len(), 5);
        for app in apps {
            assert!(!app.asks_for_system_access(), "{}", app.id);
            assert_eq!(app.screenshots.len(), 2);
            for text in [&app.notes, &app.description, &app.tagline] {
                assert!(!text.en.is_empty() && text.pt_br.as_ref().is_some_and(|s| !s.is_empty()));
            }
            for arch in ["amd64", "arm64"] {
                assert!(app.supports(arch));
                let defaults = InstallDefaults {
                    arch: arch.into(),
                    puid: 1000,
                    pgid: 1000,
                    tz: "UTC".into(),
                    files_root: "/srv/files".into(),
                };
                let file =
                    ComposeFile::render(&app.compose, &defaults.store_render(&app.id, BTreeMap::new()))
                        .unwrap();
                let check = readiness(&app.main_service).unwrap();
                assert!(
                    file.published_ports()
                        .iter()
                        .any(|port| port.service == app.main_service && port.target == check.target)
                );
                assert!(
                    check
                        .redirects
                        .iter()
                        .all(|path| path.starts_with('/') && !path.starts_with("//"))
                );
                let yaml = file.to_yaml().unwrap();
                assert!(!yaml.contains('$'));
                assert_eq!(file.services().count(), 1);
                assert_eq!(file.services().next().unwrap().0, app.main_service);
                assert_eq!(file.published_ports().len(), 1);
                assert_eq!(Some(file.published_ports()[0].published), app.web_port);
                if app.compose.contains("volumes:") {
                    assert!(yaml.contains(&format!("/srv/files/AppData/{}/data", app.id)));
                }
            }
        }
    }
}
