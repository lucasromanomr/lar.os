use std::fmt;

use crate::DomainError;

/// The server's display name: 1 to 63 characters after trimming, no control characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerName(String);

impl ServerName {
    pub const MAX_CHARS: usize = 63;

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let name = raw.trim();
        if name.is_empty() {
            return Err(DomainError::Invalid("server name cannot be empty".into()));
        }
        if name.chars().count() > Self::MAX_CHARS {
            return Err(DomainError::Invalid(format!(
                "server name can have at most {} characters",
                Self::MAX_CHARS
            )));
        }
        if name.chars().any(char::is_control) {
            return Err(DomainError::Invalid(
                "server name cannot contain control characters".into(),
            ));
        }
        Ok(Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for ServerName {
    fn default() -> Self {
        Self("LarOS".to_owned())
    }
}

impl fmt::Display for ServerName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_and_counts_characters_not_bytes() {
        assert_eq!(ServerName::parse("  Casa  ").unwrap().as_str(), "Casa");
        let accented = "é".repeat(63); // 126 bytes, 63 characters
        assert!(ServerName::parse(&accented).is_ok());
        assert!(ServerName::parse(&"a".repeat(64)).is_err());
        assert_eq!(ServerName::default().as_str(), "LarOS");
    }

    #[test]
    fn refuses_empty_and_control_characters() {
        for bad in ["", "   ", "\t\n", "a\u{0}b", "line\nbreak"] {
            assert!(ServerName::parse(bad).is_err(), "{bad:?}");
        }
    }
}
