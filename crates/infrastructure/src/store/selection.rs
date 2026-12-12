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
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub auth: bool,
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
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    screenshots: Option<Vec<String>>,
}

type Recipes = BTreeMap<String, Recipe>;

fn recipes() -> Result<Vec<(String, Recipe)>, DomainError> {
    // Keep the five featured recipes first for the Discover shelf.
    let mut all = Vec::new();
    for source in [
        include_str!("selection.yaml"),
        include_str!("projects/backup.yaml"),
        include_str!("projects/communication.yaml"),
        include_str!("projects/developer.yaml"),
        include_str!("projects/documents.yaml"),
        include_str!("projects/finance.yaml"),
        include_str!("projects/home.yaml"),
        include_str!("projects/media.yaml"),
        include_str!("projects/monitoring.yaml"),
        include_str!("projects/networking.yaml"),
        include_str!("projects/photos.yaml"),
        include_str!("projects/productivity.yaml"),
        include_str!("projects/reading.yaml"),
    ] {
        let items: Recipes = serde_saphyr::from_str(source)
            .map_err(|err| DomainError::external("LarOS store recipes", err))?;
        all.extend(items);
    }
    Ok(all)
}

/// Resolve readiness rules by the reserved service key. No third-party URLs are read.
pub(crate) fn readiness(service: &str) -> Option<&'static Readiness> {
    static CHECKS: OnceLock<BTreeMap<String, Readiness>> = OnceLock::new();
    CHECKS
        .get_or_init(|| {
            recipes()
                .unwrap_or_default()
                .into_iter()
                .map(|(service, recipe)| (service, recipe.readiness))
                .collect()
        })
        .get(service)
}

/// Resolve the packaged listings once when the aggregate cache is created.
pub(super) fn apps() -> Result<Vec<StoreApp>, DomainError> {
    let mut copy = BTreeMap::new();
    for source in [
        include_str!("../../../../web/src/i18n/store-selection.json"),
        include_str!("../../../../web/src/i18n/store-projects.json"),
    ] {
        let items: BTreeMap<String, Listing> =
            serde_json::from_str(source).map_err(|err| DomainError::external("LarOS store copy", err))?;
        copy.extend(items);
    }
    recipes()?
        .into_iter()
        .map(|(key, recipe)| {
            let listing = copy
                .remove(&key)
                .ok_or_else(|| DomainError::Invalid(format!("missing store listing for {key}")))?;
            let asset = format!("/images/store/{key}");
            let screenshots = recipe
                .screenshots
                .unwrap_or_else(|| vec![format!("{asset}.webp"), format!("{asset}-2.webp")]);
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
                icon: recipe.icon.unwrap_or_else(|| format!("{asset}.png")),
                thumbnail: screenshots.first().cloned(),
                screenshots,
                architectures: vec!["amd64".to_owned(), "arm64".to_owned()],
                main_service: key,
                web_port: Some(recipe.port),
                web_path: recipe.readiness.path.unwrap_or_else(|| "/".to_owned()),
                web_scheme: Default::default(),
                version: recipe.version,
                updated_at: None,
                compose: recipe.compose,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
