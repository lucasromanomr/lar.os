use super::StoreApp;

/// Everything the store offers right now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Catalog {
    pub apps: Vec<StoreApp>,
    pub categories: Vec<Category>,
    /// When the catalog was downloaded, Unix seconds UTC.
    pub refreshed_at: Option<i64>,
}

/// A shelf of the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub name: String,
    /// Icon name from the source's icon font (for example `play-circle-outline`).
    pub icon: String,
    pub description: String,
}

impl Catalog {
    pub fn find(&self, id: &str) -> Option<&StoreApp> {
        self.apps.iter().find(|a| a.id.as_str() == id)
    }

    /// Apps matching a free-text query and, when given, a category (both case-insensitive).
    pub fn search<'a>(
        &'a self,
        query: &str,
        category: Option<&'a str>,
    ) -> impl Iterator<Item = &'a StoreApp> {
        let query = query.trim().to_lowercase();
        self.apps
            .iter()
            .filter(move |a| category.is_none_or(|c| a.category.eq_ignore_ascii_case(c)) && a.matches(&query))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::store_app::tests::app;

    #[test]
    fn search_filters_by_text_and_category() {
        let mut photos = app("photos");
        photos.category = "Media".into();
        photos.tagline = "Your pictures".into();
        photos.description = String::new();
        let catalog = Catalog {
            apps: vec![app("speed"), photos],
            ..Catalog::default()
        };
        let ids = |q, c| catalog.search(q, c).map(|a| a.id.as_str()).collect::<Vec<_>>();
        assert_eq!(ids("", None), ["speed", "photos"]);
        assert_eq!(ids("  PICTURES ", None), ["photos"]);
        assert_eq!(ids("", Some("media")), ["photos"]);
        assert_eq!(ids("network", Some("Media")), Vec::<&str>::new());
        assert!(catalog.find("photos").is_some());
        assert!(catalog.find("nope").is_none());
    }
}
