use std::fmt;

use super::check_plain;
use crate::DomainError;

/// A password for an SMB share. Never printed: `Debug` shows `[redacted]`.
///
/// It goes only into a root-only credentials file, one `key=value` per line,
/// so it may hold `,` and `=` but no line breaks or other control characters.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

const MAX_SECRET_CHARS: usize = 256;

impl Secret {
    /// Validates a password. An empty password is allowed (some NAS accounts have none).
    pub fn parse(s: &str) -> Result<Self, DomainError> {
        if s.chars().count() > MAX_SECRET_CHARS {
            return Err(DomainError::Invalid(format!(
                "password must have at most {MAX_SECRET_CHARS} characters"
            )));
        }
        if s.chars().any(char::is_control) {
            return Err(DomainError::Invalid(
                "password must not contain control characters".into(),
            ));
        }
        Ok(Self(s.to_owned()))
    }

    /// The clear text. Call only where it is written to the credentials file or the database.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

/// SMB user name (`lucas`, `WORKGROUP/lucas`, `lucas@domain`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmbUsername(String);

const MAX_USER_CHARS: usize = 128;

impl SmbUsername {
    /// Validates a user name: not empty, no control characters, no `,` or `=`,
    /// no leading `-`.
    pub fn parse(s: &str) -> Result<Self, DomainError> {
        let s = s.trim();
        check_plain("username", s, MAX_USER_CHARS, true)?;
        Ok(Self(s.to_owned()))
    }

    /// The validated name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_never_shows_the_password() {
        let s = Secret::parse("hunter2,=x").unwrap();
        assert_eq!(format!("{s:?}"), "[redacted]");
        assert_eq!(s.expose(), "hunter2,=x");
    }

    #[test]
    fn password_rules() {
        assert!(Secret::parse("").is_ok());
        for p in ["a\nusername=root", "a\rb", "a\0", &"x".repeat(257)] {
            assert!(Secret::parse(p).is_err(), "{p:?}");
        }
    }

    #[test]
    fn username_rules() {
        assert_eq!(
            SmbUsername::parse("WORKGROUP/lucas").unwrap().as_str(),
            "WORKGROUP/lucas"
        );
        for u in ["", "-o", "a,b", "a=b", "a\nb"] {
            assert!(SmbUsername::parse(u).is_err(), "{u:?}");
        }
    }
}
