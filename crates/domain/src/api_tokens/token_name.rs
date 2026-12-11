use crate::DomainError;

/// The label a person gives a token ("Claude Desktop", "Home Assistant"): 1 to 60 characters
/// after trimming, no control characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiTokenName(String);

impl ApiTokenName {
    /// Longest accepted name, in characters.
    pub const MAX_CHARS: usize = 60;

    /// Validates and trims `value`.
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        let name = value.trim();
        if name.is_empty() {
            return Err(DomainError::invalid(
                "api_token_name_empty",
                "token name is empty",
            ));
        }
        if name.chars().count() > Self::MAX_CHARS {
            return Err(
                DomainError::invalid("api_token_name_too_long", "token name is too long")
                    .with("max", Self::MAX_CHARS),
            );
        }
        if name.chars().any(char::is_control) {
            return Err(DomainError::Invalid("token name has control characters".into()));
        }
        Ok(Self(name.to_owned()))
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_and_limits_the_name() {
        assert_eq!(ApiTokenName::parse("  Claude  ").unwrap().as_str(), "Claude");
        assert_eq!(
            ApiTokenName::parse(" ").unwrap_err().code(),
            Some("api_token_name_empty")
        );
        let long = "a".repeat(61);
        assert_eq!(
            ApiTokenName::parse(&long).unwrap_err().code(),
            Some("api_token_name_too_long")
        );
        assert!(ApiTokenName::parse("a\nb").is_err());
    }
}
