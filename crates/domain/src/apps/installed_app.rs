use std::time::SystemTime;

use super::{AppId, AppSource, WebScheme};
use crate::DomainError;
use crate::store::LocalizedText;

/// An app the LarOS manages: its record, not its containers.
#[derive(Debug, Clone, PartialEq)]
pub struct InstalledApp {
    pub id: AppId,
    pub name: String,
    /// Icon URL.
    pub icon: Option<String>,
    /// Host port of the web interface, when the app has one.
    pub web_port: Option<u16>,
    /// Path appended to the web port, `/` by default.
    pub web_path: String,
    /// Whether the web page answers HTTP or HTTPS.
    pub web_scheme: WebScheme,
    pub source: AppSource,
    /// Version label shown to the user (the store version or the main image tag).
    pub version: Option<String>,
    pub installed_at: SystemTime,
    /// The catalog's install notes (default sign-in, first steps), kept from
    /// the store entry; empty for apps that did not come from the store.
    pub notes: LocalizedText,
}

/// A bundled app's own endpoint after install-time port overrides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionEndpoint {
    /// The owning Compose project.
    pub project: super::ComposeProject,
    /// The reviewed service name, independent of the user-visible title.
    pub service: String,
    /// Expected host-side TCP port.
    pub port: u16,
}

impl InstalledApp {
    /// Custom apps and remote catalogs cannot opt into server-side probes.
    pub fn selection_endpoint(&self) -> Option<SelectionEndpoint> {
        let AppSource::Store { store_id } = &self.source else {
            return None;
        };
        if store_id != self.id.as_str() || self.web_scheme != WebScheme::Http {
            return None;
        }
        Some(SelectionEndpoint {
            project: self.id.project(),
            service: store_id.strip_prefix("laros--")?.to_owned(),
            port: self.web_port.filter(|p| *p != 0)?,
        })
    }
}

/// An app described by its own Compose file instead of a store entry: what the
/// user pastes, or what a migration hands over.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomApp {
    pub id: AppId,
    pub name: String,
    pub icon: Option<String>,
    pub web_port: Option<u16>,
    pub web_path: String,
    /// The Compose YAML, written as given apart from the LarOS's own substitutions.
    pub compose: String,
    pub source: AppSource,
}

impl CustomApp {
    /// Checks the fields people type: a short name, an `http(s)` icon link and
    /// a web path starting with `/`. The compose file is checked when parsed.
    pub fn check(&self) -> Result<(), DomainError> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
            return Err(super::app_settings::name_length());
        }
        if let Some(icon) = &self.icon {
            let web = icon.starts_with("https://") || icon.starts_with("http://");
            if !web || icon.len() > 2048 || icon.chars().any(|c| c.is_whitespace() || c.is_control()) {
                return Err(DomainError::invalid(
                    "app_icon_not_link",
                    "the icon must be an http(s) link",
                ));
            }
        }
        let path = &self.web_path;
        if !path.starts_with('/')
            || path.len() > 256
            || path.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(DomainError::invalid(
                "app_web_path_relative",
                "the web path must start with /",
            ));
        }
        if self.web_port == Some(0) {
            return Err(DomainError::invalid(
                "app_web_port_zero",
                "the web port cannot be 0",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> CustomApp {
        CustomApp {
            id: AppId::parse("notes").unwrap(),
            name: "Notes".into(),
            icon: Some("https://example.com/notes.png".into()),
            web_port: Some(8080),
            web_path: "/".into(),
            compose: String::new(),
            source: AppSource::Custom,
        }
    }

    #[test]
    fn accepts_ordinary_fields() {
        assert!(app().check().is_ok());
        assert!(
            CustomApp {
                icon: None,
                web_port: None,
                ..app()
            }
            .check()
            .is_ok()
        );
    }

    #[test]
    fn rejects_bad_fields() {
        for bad in [
            CustomApp {
                name: " ".into(),
                ..app()
            },
            CustomApp {
                name: "x".repeat(65),
                ..app()
            },
            CustomApp {
                icon: Some("javascript:alert(1)".into()),
                ..app()
            },
            CustomApp {
                icon: Some("https://a b".into()),
                ..app()
            },
            CustomApp {
                web_path: "admin".into(),
                ..app()
            },
            CustomApp {
                web_path: "/a\nb".into(),
                ..app()
            },
            CustomApp {
                web_port: Some(0),
                ..app()
            },
        ] {
            assert!(matches!(bad.check(), Err(DomainError::Rule { .. })), "{bad:?}");
        }
    }
}
