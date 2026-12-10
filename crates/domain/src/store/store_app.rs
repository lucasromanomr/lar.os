use std::sync::Arc;

use crate::apps::AppId;

/// One app of the store catalog, already converted from the source format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreApp {
    pub id: AppId,
    pub name: String,
    pub tagline: String,
    pub description: String,
    pub category: String,
    pub developer: String,
    pub icon: String,
    pub screenshots: Vec<String>,
    /// Docker platform names (`amd64`, `arm64`...). Empty means "not stated".
    pub architectures: Vec<String>,
    /// Service whose port is the app's web page.
    pub main_service: String,
    /// Host port of the web page, if the app has one.
    pub web_port: Option<u16>,
    /// Path of the web page, starting with `/`.
    pub web_path: String,
    /// Tag of the main service's image.
    pub version: String,
    /// Host ports the compose file publishes, per service.
    pub ports: Vec<ServicePort>,
    /// The compose file as the store wrote it. Shared, since it is big and read-only.
    pub compose: Arc<str>,
}

/// A host port one service publishes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServicePort {
    pub service: String,
    pub published: u16,
    pub target: u16,
    pub protocol: PortProtocol,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PortProtocol {
    Tcp,
    Udp,
}

impl PortProtocol {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tcp => "tcp",
            Self::Udp => "udp",
        }
    }
}

impl StoreApp {
    /// Whether the app runs on `arch`. Apps that state no architectures are trusted.
    pub fn supports(&self, arch: &str) -> bool {
        self.architectures.is_empty() || self.architectures.iter().any(|a| a == arch)
    }

    /// Case-insensitive search over id, name, tagline, description and developer.
    /// `query` must already be lowercase; an empty query matches everything.
    pub fn matches(&self, query: &str) -> bool {
        query.is_empty()
            || [
                self.id.as_str(),
                &self.name,
                &self.tagline,
                &self.description,
                &self.developer,
            ]
            .iter()
            .any(|field| field.to_lowercase().contains(query))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn app(id: &str) -> StoreApp {
        StoreApp {
            id: AppId::parse(id).unwrap(),
            name: id.to_uppercase(),
            tagline: "Speed test".into(),
            description: "Measure your network".into(),
            category: "Networking".into(),
            developer: "Someone".into(),
            icon: String::new(),
            screenshots: vec![],
            architectures: vec!["amd64".into(), "arm64".into()],
            main_service: id.into(),
            web_port: Some(3004),
            web_path: "/".into(),
            version: "1.0".into(),
            ports: vec![],
            compose: Arc::from(""),
        }
    }

    #[test]
    fn supports_listed_architectures_or_any_when_unstated() {
        let mut a = app("speed");
        assert!(a.supports("arm64"));
        assert!(!a.supports("riscv64"));
        a.architectures.clear();
        assert!(a.supports("riscv64"));
    }

    #[test]
    fn matches_is_case_insensitive_over_text_fields() {
        let a = app("speed");
        assert!(a.matches(""));
        assert!(a.matches("network"));
        assert!(a.matches("speed"));
        assert!(!a.matches("photos"));
    }
}
