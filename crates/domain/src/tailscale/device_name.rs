//! The name the server takes on the tailnet.

use std::fmt;

use crate::DomainError;

/// One DNS label: 1–63 of `a-z`, `0-9` and `-`, not starting or ending with `-`.
/// Upper case is folded, so `Lar-Pi` becomes `lar-pi`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceName(String);

impl DeviceName {
    /// Checks and lower-cases `raw`.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let name = raw.trim().to_ascii_lowercase();
        let ok = (1..=63).contains(&name.len())
            && !name.starts_with('-')
            && !name.ends_with('-')
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !ok {
            return Err(DomainError::Invalid(
                "the device name may use only letters, digits and hyphens".into(),
            ));
        }
        Ok(Self(name))
    }

    /// The name as the client gets it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DeviceName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_only() {
        assert_eq!(DeviceName::parse("Lar-Pi").unwrap().as_str(), "lar-pi");
        for bad in ["", "-lar", "lar-", "lar.home", "lar pi", &"a".repeat(64)] {
            assert!(DeviceName::parse(bad).is_err(), "{bad}");
        }
    }
}
