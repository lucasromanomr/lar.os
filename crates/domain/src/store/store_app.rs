use super::{AppId, LocalizedText, SearchText};

/// One app the store offers, in the LarOS's own format, whatever catalog it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct StoreApp {
    pub id: AppId,
    /// Which catalog the app came from, such as `casaos`.
    pub store_id: String,
    /// The app's id inside that catalog (`org.icewhale.jellyfin`), kept to match
    /// apps installed by the original system.
    pub source_app_id: Option<String>,
    pub name: String,
    pub tagline: LocalizedText,
    pub description: LocalizedText,
    pub release_notes: LocalizedText,
    /// What the user needs before and right after installing: default
    /// sign-in details and first-run steps (CasaOS `tips.before_install`).
    /// Plain text where `` `code` `` marks values to copy; empty when none.
    pub notes: LocalizedText,
    pub category: String,
    /// Who makes the software.
    pub developer: String,
    /// Who packaged it for the catalog.
    pub author: String,
    pub icon: String,
    pub thumbnail: Option<String>,
    pub screenshots: Vec<String>,
    /// Docker platforms such as `amd64` and `arm64`. Empty means unknown.
    pub architectures: Vec<String>,
    /// Compose service that serves the app's web page.
    pub main_service: String,
    /// Host port of the web page, if the app has one.
    pub web_port: Option<u16>,
    /// Path of the web page on that port, always starting with one `/`.
    pub web_path: String,
    /// Whether the web page answers HTTP or HTTPS (CasaOS `scheme`).
    pub web_scheme: crate::apps::WebScheme,
    pub version: String,
    /// When the catalog last changed the app, as the catalog wrote it (usually `YYYY-MM-DD`).
    pub updated_at: Option<String>,
    /// The original Compose file, untouched.
    pub compose: String,
}

impl StoreApp {
    /// Whether the app runs on `arch`. Apps that list no architecture are assumed to run anywhere.
    pub fn supports(&self, arch: &str) -> bool {
        self.architectures.is_empty() || self.architectures.iter().any(|a| a.eq_ignore_ascii_case(arch))
    }

    /// Whether the search appears in the name, tagline (any language) or developer.
    pub fn matches(&self, query: &SearchText) -> bool {
        query.found_in(&self.name)
            || query.found_in(&self.tagline.en)
            || self.tagline.pt_br.as_deref().is_some_and(|t| query.found_in(t))
            || query.found_in(&self.developer)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A minimal app for tests in this crate.
    pub(crate) fn app(id: &str, name: &str, category: &str) -> StoreApp {
        StoreApp {
            id: AppId::parse(id).unwrap(),
            store_id: "test".into(),
            source_app_id: None,
            name: name.into(),
            tagline: LocalizedText::default(),
            description: LocalizedText::default(),
            release_notes: LocalizedText::default(),
            notes: LocalizedText::default(),
            category: category.into(),
            developer: String::new(),
            author: String::new(),
            icon: String::new(),
            thumbnail: None,
            screenshots: vec![],
            architectures: vec![],
            main_service: id.into(),
            web_port: None,
            web_path: "/".into(),
            web_scheme: Default::default(),
            version: "1".into(),
            updated_at: None,
            compose: String::new(),
        }
    }

    #[test]
    fn supports_listed_or_unknown_architectures() {
        let mut a = app("x", "X", "Media");
        assert!(a.supports("arm64"));
        a.architectures = vec!["amd64".into()];
        assert!(!a.supports("arm64"));
        assert!(a.supports("AMD64"));
    }

    #[test]
    fn matches_name_tagline_and_developer() {
        let mut a = app("jf", "Jellyfin", "Media");
        a.tagline = LocalizedText::new("Media system", Some("Sistema de mídia".into()));
        a.developer = "Jellyfin Team".into();
        for q in ["jelly", "MIDIA", "system", "team"] {
            assert!(a.matches(&SearchText::new(q).unwrap()), "{q}");
        }
        assert!(!a.matches(&SearchText::new("plex").unwrap()));
    }
}
