use std::collections::HashSet;
use std::sync::Arc;
use std::time::SystemTime;

use super::search_text::fold;
use super::{AppId, StoreApp};

/// A group of apps in the store, such as `Media`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreCategory {
    pub name: String,
    /// Icon name the catalog suggests (Material Design Icons), if any.
    pub icon: Option<String>,
    /// How many apps are in it.
    pub count: u32,
}

/// Everything the store knows at one moment: apps sorted by name, categories,
/// and the catalog's own picks.
#[derive(Debug, Clone)]
pub struct Catalog {
    apps: Vec<Arc<StoreApp>>,
    categories: Vec<StoreCategory>,
    featured: Vec<AppId>,
    recommended: Vec<AppId>,
    fetched_at: SystemTime,
    source_etag: Option<String>,
}

impl Catalog {
    /// Keeps the first app of each id, sorts apps by name, drops picks that
    /// name no app, and counts the apps of each category. `categories` gives
    /// the order and icons; categories that only apps mention go last.
    pub fn new(
        apps: Vec<StoreApp>,
        categories: Vec<StoreCategory>,
        featured: Vec<AppId>,
        recommended: Vec<AppId>,
        fetched_at: SystemTime,
        source_etag: Option<String>,
    ) -> Self {
        let mut seen = HashSet::new();
        let mut apps: Vec<Arc<StoreApp>> = apps
            .into_iter()
            .filter(|a| seen.insert(a.id.clone()))
            .map(Arc::new)
            .collect();
        apps.sort_by_cached_key(|a| (fold(&a.name), a.id.clone()));
        let known = |ids: Vec<AppId>| -> Vec<AppId> {
            let mut once = HashSet::new();
            ids.into_iter()
                .filter(|id| seen.contains(id) && once.insert(id.clone()))
                .collect()
        };
        let featured = known(featured);
        let recommended = known(recommended);
        let mut catalog = Self {
            apps,
            categories,
            featured,
            recommended,
            fetched_at,
            source_etag,
        };
        catalog.categories = catalog.categories_for(None);
        catalog
    }

    pub fn apps(&self) -> &[Arc<StoreApp>] {
        &self.apps
    }

    // shortcut: linear scan; the catalog has a few hundred apps.
    pub fn app(&self, id: &AppId) -> Option<&Arc<StoreApp>> {
        self.apps.iter().find(|a| &a.id == id)
    }

    /// Categories with at least one app, counted over all apps.
    pub fn categories(&self) -> &[StoreCategory] {
        &self.categories
    }

    pub fn featured(&self) -> &[AppId] {
        &self.featured
    }

    pub fn recommended(&self) -> &[AppId] {
        &self.recommended
    }

    pub fn fetched_at(&self) -> SystemTime {
        self.fetched_at
    }

    /// Version tag the source gave this catalog, to ask later whether it changed.
    pub fn source_etag(&self) -> Option<&str> {
        self.source_etag.as_deref()
    }

    /// Categories with at least one app that runs on `arch` (all apps when `None`).
    pub fn categories_for(&self, arch: Option<&str>) -> Vec<StoreCategory> {
        let visible: Vec<&StoreApp> = self
            .apps
            .iter()
            .map(AsRef::as_ref)
            .filter(|a| arch.is_none_or(|arch| a.supports(arch)))
            .collect();
        let count = |name: &str| {
            let n = visible.iter().filter(|a| a.category == name).count();
            u32::try_from(n).unwrap_or(u32::MAX)
        };
        let mut out: Vec<StoreCategory> = Vec::new();
        for c in &self.categories {
            if !out.iter().any(|o| o.name == c.name) {
                out.push(StoreCategory {
                    count: count(&c.name),
                    ..c.clone()
                });
            }
        }
        let mut extra: Vec<&str> = visible
            .iter()
            .map(|a| a.category.as_str())
            .filter(|name| !name.is_empty() && !out.iter().any(|o| o.name == *name))
            .collect();
        extra.sort_unstable();
        extra.dedup();
        for name in extra {
            out.push(StoreCategory {
                name: name.to_owned(),
                icon: None,
                count: count(name),
            });
        }
        out.retain(|c| c.count > 0);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::store_app::tests::app;
    use super::*;

    fn id(s: &str) -> AppId {
        AppId::parse(s).unwrap()
    }

    fn cat(name: &str) -> StoreCategory {
        StoreCategory {
            name: name.into(),
            icon: Some(format!("{name}-icon")),
            count: 99,
        }
    }

    fn sample() -> Catalog {
        let mut arm = app("zeta", "Zeta", "Tools");
        arm.architectures = vec!["arm64".into()];
        Catalog::new(
            vec![
                app("b", "beta", "Media"),
                app("a", "Álpha", "Media"),
                app("b", "duplicate", "Other"),
                arm,
            ],
            vec![cat("Media"), cat("Empty"), cat("Media")],
            vec![id("b"), id("ghost"), id("b")],
            vec![id("zeta")],
            SystemTime::UNIX_EPOCH,
            Some("\"v1\"".into()),
        )
    }

    #[test]
    fn keeps_first_app_of_each_id_sorted_by_name() {
        let c = sample();
        let names: Vec<&str> = c.apps().iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Álpha", "beta", "Zeta"]);
        assert_eq!(c.app(&id("b")).unwrap().category, "Media");
        assert!(c.app(&id("ghost")).is_none());
    }

    #[test]
    fn drops_unknown_and_repeated_picks() {
        let c = sample();
        assert_eq!(c.featured(), [id("b")]);
        assert_eq!(c.recommended(), [id("zeta")]);
        assert_eq!(c.source_etag(), Some("\"v1\""));
    }

    #[test]
    fn counts_categories_in_declared_order() {
        let c = sample();
        let got: Vec<(&str, u32, bool)> = c
            .categories()
            .iter()
            .map(|c| (c.name.as_str(), c.count, c.icon.is_some()))
            .collect();
        assert_eq!(got, [("Media", 2, true), ("Tools", 1, false)]);
        let amd: Vec<String> = c
            .categories_for(Some("amd64"))
            .into_iter()
            .map(|c| c.name)
            .collect();
        assert_eq!(amd, ["Media"]);
    }
}
