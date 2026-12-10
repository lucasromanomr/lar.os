use std::fmt;

use crate::DomainError;

/// Identifier of a store app: 1 to 63 of `a-z`, `0-9` and `-`, never starting
/// or ending with `-`. Safe as a URL segment, a folder name and a Compose project name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AppId(String);

impl AppId {
    pub const MAX_LEN: usize = 63;

    /// Accepts an id exactly as given (from a URL or our own cache).
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let valid = !raw.is_empty()
            && raw.len() <= Self::MAX_LEN
            && !raw.starts_with('-')
            && !raw.ends_with('-')
            && raw
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if valid {
            Ok(Self(raw.to_owned()))
        } else {
            Err(DomainError::Invalid(format!(
                "app id must be 1 to {} lowercase letters, digits or dashes",
                Self::MAX_LEN
            )))
        }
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
        while id.ends_with('-') {
            id.pop();
        }
        if id.len() > Self::MAX_LEN {
            id.truncate(Self::MAX_LEN);
            while id.ends_with('-') {
                id.pop();
            }
        }
        Self::parse(&id)
    }

    pub fn as_str(&self) -> &str {
        &self.0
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
    fn parse_accepts_only_the_strict_form() {
        assert_eq!(AppId::parse("node-red").unwrap().as_str(), "node-red");
        for bad in ["", "Node", "a_b", "-a", "a-", "a.b", "../x", &"a".repeat(64)] {
            assert!(AppId::parse(bad).is_err(), "{bad}");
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
}
