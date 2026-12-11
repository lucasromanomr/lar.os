use std::fmt;
use std::time::SystemTime;

use super::{LinkIcon, LinkUrl};
use crate::DomainError;

/// The name shown under a link's icon: 1 to 40 characters, trimmed, no control characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkTitle(String);

impl LinkTitle {
    /// Longest title, in characters.
    pub const MAX_CHARS: usize = 40;

    /// Trims and checks a title.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let title = raw.trim();
        if title.is_empty() {
            return Err(DomainError::Invalid("the link title is empty".into()));
        }
        if title.chars().count() > Self::MAX_CHARS {
            return Err(DomainError::Invalid(format!(
                "the link title is longer than {} characters",
                Self::MAX_CHARS
            )));
        }
        if title.chars().any(char::is_control) {
            return Err(DomainError::Invalid(
                "the link title has control characters".into(),
            ));
        }
        Ok(Self(title.to_owned()))
    }

    /// The title as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for LinkTitle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What the user typed for a link: a title, an address and the picture its tile shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewLink {
    pub title: LinkTitle,
    pub url: LinkUrl,
    pub icon: LinkIcon,
}

/// A saved link shortcut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub id: i64,
    pub title: LinkTitle,
    pub url: LinkUrl,
    pub icon: LinkIcon,
    pub created_at: SystemTime,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_are_trimmed_and_checked() {
        assert_eq!(
            LinkTitle::parse("  Router ").map(|t| t.to_string()).ok(),
            Some("Router".into())
        );
        assert!(LinkTitle::parse("Câmeras 📷").is_ok());
        assert!(LinkTitle::parse("  ").is_err());
        assert!(LinkTitle::parse("a\tb").is_err());
        assert!(
            LinkTitle::parse(&"é".repeat(40)).is_ok(),
            "counts characters, not bytes"
        );
        assert!(LinkTitle::parse(&"x".repeat(41)).is_err());
    }
}
