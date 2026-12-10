use std::fmt;
use std::time::SystemTime;

use super::MacAddress;
use crate::DomainError;

/// The label a user gives a machine to wake: 1 to 64 characters, trimmed, no control characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceName(String);

impl DeviceName {
    /// Longest name, in characters.
    pub const MAX_CHARS: usize = 64;

    /// Trims and checks a name.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let name = raw.trim();
        if name.is_empty() {
            return Err(DomainError::Invalid("the device name is empty".into()));
        }
        if name.chars().count() > Self::MAX_CHARS {
            return Err(DomainError::Invalid(format!(
                "the device name is longer than {} characters",
                Self::MAX_CHARS
            )));
        }
        if name.chars().any(char::is_control) {
            return Err(DomainError::Invalid(
                "the device name has control characters".into(),
            ));
        }
        Ok(Self(name.to_owned()))
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DeviceName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A device about to be saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewWolDevice {
    pub name: DeviceName,
    pub mac: MacAddress,
}

/// A saved machine that can be woken over the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WolDevice {
    pub id: i64,
    pub name: DeviceName,
    pub mac: MacAddress,
    pub created_at: SystemTime,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_trimmed_and_checked() {
        assert_eq!(
            DeviceName::parse("  Desktop ").map(|n| n.to_string()).ok(),
            Some("Desktop".into())
        );
        assert!(DeviceName::parse("Sala de estar 💻").is_ok());
        assert!(DeviceName::parse("   ").is_err());
        assert!(DeviceName::parse("a\nb").is_err());
        assert!(DeviceName::parse(&"x".repeat(64)).is_ok());
        assert!(DeviceName::parse(&"x".repeat(65)).is_err());
        assert!(
            DeviceName::parse(&"é".repeat(64)).is_ok(),
            "counts characters, not bytes"
        );
    }
}
