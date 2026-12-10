use std::fmt;

use crate::DomainError;

/// Folder name of a remote mount under `Volumes/` (`Family NAS`).
///
/// One path component: no `/`, `\` or control characters, not `.` or `..`
/// and no leading dot. Surrounding spaces are trimmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MountName(String);

const MAX_CHARS: usize = 64;

impl MountName {
    /// Validates a folder name chosen by the user.
    pub fn parse(s: &str) -> Result<Self, DomainError> {
        let s = s.trim();
        let invalid = |why: &str| Err(DomainError::Invalid(format!("name {why}")));
        if s.is_empty() {
            return invalid("must not be empty");
        }
        if s.chars().count() > MAX_CHARS {
            return invalid(&format!("must have at most {MAX_CHARS} characters"));
        }
        if s.contains(['/', '\\']) || s.chars().any(char::is_control) {
            return invalid("must not contain '/', '\\' or control characters");
        }
        if s.starts_with('.') {
            return invalid("must not start with '.'");
        }
        Ok(Self(s.to_owned()))
    }

    /// The validated name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MountName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_plain_names() {
        assert_eq!(MountName::parse(" Family NAS ").unwrap().as_str(), "Family NAS");
        assert_eq!(MountName::parse("Fotos, 2024").unwrap().as_str(), "Fotos, 2024");
    }

    #[test]
    fn never_yields_a_path() {
        for n in [
            "",
            " ",
            ".",
            "..",
            "../etc",
            "a/b",
            "a\\b",
            ".hidden",
            "a\nb",
            &"x".repeat(65),
        ] {
            assert!(MountName::parse(n).is_err(), "{n:?}");
        }
    }
}
