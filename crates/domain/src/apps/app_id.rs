use std::fmt;

use crate::DomainError;

/// Name of an app, installed or in the store: `[a-z0-9-]`, 1 to 63 characters, no dash at
/// either end. It names the app's folder, its Compose project and its URL path,
/// so it can never carry a path separator or anything a shell would read.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AppId(String);

impl AppId {
    pub const MAX_LEN: usize = 63;

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let ok_chars = raw
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if raw.is_empty()
            || raw.len() > Self::MAX_LEN
            || !ok_chars
            || raw.starts_with('-')
            || raw.ends_with('-')
        {
            let message = format!(
                "app id must be 1-{} lowercase letters, digits or inner dashes",
                Self::MAX_LEN
            );
            return Err(DomainError::invalid("app_id_invalid", message).with("max", Self::MAX_LEN));
        }
        Ok(Self(raw.to_owned()))
    }

    /// Builds an id from a free-form name such as a catalog folder (`Node-RED`,
    /// `llama.cpp`): lowercase, anything else becomes one `-`, ends trimmed.
    pub fn normalize(name: &str) -> Result<Self, DomainError> {
        let mut id = String::with_capacity(name.len());
        for c in name.chars() {
            if c.is_ascii_alphanumeric() {
                id.push(c.to_ascii_lowercase());
            } else if !id.is_empty() && !id.ends_with('-') {
                id.push('-');
            }
        }
        id.truncate(Self::MAX_LEN);
        while id.ends_with('-') {
            id.pop();
        }
        Self::parse(&id)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The Compose project that runs this app: `lar-<id>`.
    pub fn project(&self) -> ComposeProject {
        ComposeProject(format!("{}{}", ComposeProject::PREFIX, self.0))
    }
}

impl fmt::Display for AppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A Docker Compose project name owned by the LarOS (`lar-<app id>`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ComposeProject(String);

impl ComposeProject {
    pub const PREFIX: &'static str = "lar-";

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The app behind a project name, when the project is one of ours.
    pub fn app_of(project: &str) -> Option<AppId> {
        project
            .strip_prefix(Self::PREFIX)
            .and_then(|id| AppId::parse(id).ok())
    }
}

impl fmt::Display for ComposeProject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_simple_ids() {
        for ok in ["a", "jellyfin", "home-assistant", "app2", &"x".repeat(63)] {
            assert_eq!(AppId::parse(ok).unwrap().as_str(), ok);
        }
    }

    #[test]
    fn rejects_unsafe_ids() {
        for bad in [
            "",
            "-a",
            "a-",
            "A",
            "a_b",
            "a/b",
            "..",
            "a b",
            "ação",
            &"x".repeat(64),
        ] {
            assert!(AppId::parse(bad).is_err(), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn normalize_folds_folder_names() {
        let n = |s: &str| AppId::normalize(s).unwrap().to_string();
        assert_eq!(n("Node-RED"), "node-red");
        assert_eq!(n("llama.cpp"), "llama-cpp");
        assert_eq!(n("Emby_Nvidia"), "emby-nvidia");
        assert_eq!(n("  2FAuth  "), "2fauth");
        assert_eq!(n("a--b__c"), "a-b-c");
        assert!(AppId::normalize("...").is_err());
        assert_eq!(n(&"x".repeat(100)).len(), AppId::MAX_LEN);
    }

    #[test]
    fn project_round_trip() {
        let id = AppId::parse("immich").unwrap();
        assert_eq!(id.project().as_str(), "lar-immich");
        assert_eq!(ComposeProject::app_of("lar-immich"), Some(id));
        assert_eq!(ComposeProject::app_of("immich"), None);
        assert_eq!(ComposeProject::app_of("lar-"), None);
    }
}
