use std::fmt;

use crate::DomainError;

/// A login name: 3 to 32 characters of `a-z`, `0-9`, `_`, `.` or `-`, always lowercase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Username(String);

impl Username {
    /// Lowercases the input, then checks the rules.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let name = raw.trim().to_lowercase();
        if !(3..=32).contains(&name.chars().count()) {
            return Err(DomainError::Invalid("username must be 3 to 32 characters".into()));
        }
        if !name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.' | '-'))
        {
            return Err(DomainError::Invalid(
                "username may only use a-z, 0-9, '_', '.' and '-'".into(),
            ));
        }
        Ok(Self(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Username {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_lowercase() {
        assert_eq!(Username::parse("Lucas.R-1_").unwrap().as_str(), "lucas.r-1_");
    }

    #[test]
    fn enforces_length() {
        assert!(Username::parse("ab").is_err());
        assert!(Username::parse("abc").is_ok());
        assert!(Username::parse(&"a".repeat(32)).is_ok());
        assert!(Username::parse(&"a".repeat(33)).is_err());
    }

    #[test]
    fn rejects_other_characters() {
        for bad in ["lu cas", "lucas!", "luçás", "lu/cas", "ação"] {
            assert!(Username::parse(bad).is_err(), "{bad}");
        }
    }
}
