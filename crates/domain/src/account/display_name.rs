use std::fmt;

use crate::DomainError;

/// The name shown instead of the login name: 1 to 64 characters, no control characters,
/// trimmed. Free text, so any script and emoji are fine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayName(String);

impl DisplayName {
    /// Longest accepted name, in characters.
    pub const MAX_CHARS: usize = 64;

    /// `Ok(None)` for blank input, which clears the name.
    pub fn parse_optional(raw: &str) -> Result<Option<Self>, DomainError> {
        let name = raw.trim();
        if name.is_empty() {
            return Ok(None);
        }
        if name.chars().count() > Self::MAX_CHARS {
            return Err(
                DomainError::invalid("account_display_name_too_long", "display name is too long")
                    .with("max", Self::MAX_CHARS),
            );
        }
        if name.chars().any(char::is_control) {
            return Err(DomainError::invalid(
                "account_display_name_invalid",
                "display name has control characters",
            ));
        }
        Ok(Some(Self(name.to_owned())))
    }

    /// The name as stored.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DisplayName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_clears_and_text_is_trimmed() {
        assert_eq!(DisplayName::parse_optional("   ").unwrap(), None);
        let name = DisplayName::parse_optional("  Lucas Romano 🏡 ")
            .unwrap()
            .unwrap();
        assert_eq!(name.as_str(), "Lucas Romano 🏡");
    }

    #[test]
    fn limits_length_in_characters() {
        assert!(DisplayName::parse_optional(&"á".repeat(64)).unwrap().is_some());
        let err = DisplayName::parse_optional(&"á".repeat(65)).unwrap_err();
        assert_eq!(err.code(), Some("account_display_name_too_long"));
    }

    #[test]
    fn rejects_control_characters() {
        let err = DisplayName::parse_optional("Lu\ncas").unwrap_err();
        assert_eq!(err.code(), Some("account_display_name_invalid"));
    }
}
