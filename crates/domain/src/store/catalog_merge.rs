//! One store out of many sources: the rule that names outside apps.

use std::time::SystemTime;

use super::{AppId, Catalog, StoreApp, StoreSource};

/// Joins the catalogs of the enabled sources into the one the store shows.
///
/// - Apps of the built-in source keep their ids; apps of an outside source get
///   `<source>-<id>` (`bigbear-jellyfin`), so two sources never fight over a
///   name and an installed app always points back to the copy it came from.
///   Apps whose prefixed id would be too long are left out.
/// - Every app is marked with its source's id.
/// - Featured and recommended picks come from the built-in source only: an
///   outside source cannot push its apps to the front page.
/// - Categories keep the order and icons of the built-in source first.
pub fn merge_catalogs(parts: &[(&StoreSource, &Catalog)], fetched_at: SystemTime) -> Catalog {
    let mut ordered: Vec<&(&StoreSource, &Catalog)> = parts.iter().collect();
    ordered.sort_by_key(|(source, _)| !source.builtin);
    let mut apps = Vec::new();
    let mut categories = Vec::new();
    let mut featured = Vec::new();
    let mut recommended = Vec::new();
    for (source, catalog) in ordered {
        apps.extend(catalog.apps().iter().filter_map(|a| renamed(source, a)));
        categories.extend(catalog.categories().iter().cloned());
        if source.builtin {
            featured.extend(catalog.featured().iter().cloned());
            recommended.extend(catalog.recommended().iter().cloned());
        }
    }
    Catalog::new(apps, categories, featured, recommended, fetched_at, None)
}

fn renamed(source: &StoreSource, app: &StoreApp) -> Option<StoreApp> {
    let id = if source.builtin {
        app.id.clone()
    } else {
        AppId::parse(&format!("{}-{}", source.id, app.id)).ok()?
    };
    Some(StoreApp {
        id,
        store_id: source.id.to_string(),
        ..app.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::super::store_app::tests::app;
    use super::super::{SourceId, SourceKind, SourceUrl, StoreCategory};
    use super::*;

    fn source(id: &str, builtin: bool) -> StoreSource {
        StoreSource {
            id: SourceId::parse(id).unwrap(),
            name: id.into(),
            url: SourceUrl::parse("https://example.com/a.zip").unwrap(),
            kind: SourceKind::Casaos,
            enabled: true,
            builtin,
        }
    }

    fn catalog(apps: Vec<StoreApp>, category: &str) -> Catalog {
        let ids: Vec<AppId> = apps.iter().map(|a| a.id.clone()).collect();
        let cats = vec![StoreCategory {
            name: category.into(),
            icon: Some(format!("{category}-icon")),
            count: 0,
        }];
        Catalog::new(
            apps,
            cats,
            ids.clone(),
            ids,
            SystemTime::UNIX_EPOCH,
            Some("etag".into()),
        )
    }

    #[test]
    fn outside_apps_get_their_source_prefix_and_no_picks() {
        let casaos = source("casaos", true);
        let bear = source("bigbear", false);
        let official = catalog(vec![app("jellyfin", "Jellyfin", "Media")], "Media");
        let outside = catalog(
            vec![
                app("jellyfin", "Jellyfin", "Media"),
                app("x", "Tool", "Utilities"),
                app(&"y".repeat(60), "Long", "Media"),
            ],
            "Utilities",
        );
        // Outside first on purpose: the built-in source still comes first.
        let merged = merge_catalogs(&[(&bear, &outside), (&casaos, &official)], SystemTime::UNIX_EPOCH);
        let got: Vec<(&str, &str)> = merged
            .apps()
            .iter()
            .map(|a| (a.id.as_str(), a.store_id.as_str()))
            .collect();
        // Sorted by name, then id.
        assert_eq!(
            got,
            [
                ("bigbear-jellyfin", "bigbear"),
                ("jellyfin", "casaos"),
                ("bigbear-x", "bigbear")
            ]
        );
        assert_eq!(merged.featured(), [AppId::parse("jellyfin").unwrap()]);
        assert_eq!(merged.recommended(), [AppId::parse("jellyfin").unwrap()]);
        let cats: Vec<&str> = merged.categories().iter().map(|c| c.name.as_str()).collect();
        assert_eq!(cats, ["Media", "Utilities"]);
        assert_eq!(merged.source_etag(), None);
    }

    #[test]
    fn nothing_in_nothing_out() {
        assert!(merge_catalogs(&[], SystemTime::UNIX_EPOCH).apps().is_empty());
    }
}
