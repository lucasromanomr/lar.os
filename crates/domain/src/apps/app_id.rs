use std::fmt;

use crate::DomainError;

/// Name of an app: lowercase letters, digits, `-` and `_`, starting with a
/// letter or digit, at most 60 characters. Safe as a directory name and, with
/// the `lar-` prefix, as a Docker Compose project name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AppId(String);

/// Compose projects Lar manages are named `lar-<app id>`.
const PROJECT_PREFIX: &str = "lar-";

impl AppId {
    pub const MAX_LEN: usize = 60;

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let valid_char = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_';
        let starts_ok = raw.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit());
        if !starts_ok || raw.len() > Self::MAX_LEN || !raw.chars().all(valid_char) {
            return Err(DomainError::Invalid(format!(
                "app id must be 1 to {} lowercase letters, digits, '-' or '_', got \"{raw}\"",
                Self::MAX_LEN
            )));
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The Docker Compose project that runs this app.
    pub fn project(&self) -> String {
        format!("{PROJECT_PREFIX}{}", self.0)
    }

    /// The app a compose project belongs to, if Lar manages that project.
    pub fn from_project(project: &str) -> Option<Self> {
        project
            .strip_prefix(PROJECT_PREFIX)
            .and_then(|id| Self::parse(id).ok())
    }
}

impl fmt::Display for AppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_simple_names() {
        for ok in ["jellyfin", "uptime-kuma", "a_b", "2fauth", "x"] {
            assert_eq!(AppId::parse(ok).unwrap().as_str(), ok);
        }
    }

    #[test]
    fn rejects_anything_unsafe_in_paths_or_project_names() {
        let long = "a".repeat(61);
        for bad in [
            "",
            "..",
            "a/b",
            "-x",
            "_x",
            "A",
            "a.b",
            "a b",
            "a\0",
            "é",
            long.as_str(),
        ] {
            assert!(
                matches!(AppId::parse(bad), Err(DomainError::Invalid(_))),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn maps_to_and_from_project_names() {
        let id = AppId::parse("immich").unwrap();
        assert_eq!(id.project(), "lar-immich");
        assert_eq!(AppId::from_project("lar-immich"), Some(id));
        assert_eq!(AppId::from_project("immich"), None);
        assert_eq!(AppId::from_project("lar-"), None);
    }
}
