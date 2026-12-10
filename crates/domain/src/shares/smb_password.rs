use std::fmt;

use crate::DomainError;

/// A password for signing in to the shares: 8 to 127 characters, no control
/// characters (it is fed to `smbpasswd` line by line). Kept only by Samba;
/// never stored by LarOS and never printed.
#[derive(Clone)]
pub struct SmbPassword(String);

impl SmbPassword {
    pub const MIN_CHARS: usize = 8;
    /// Samba's own limit for NT passwords.
    pub const MAX_CHARS: usize = 127;

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let count = raw.chars().count();
        if !(Self::MIN_CHARS..=Self::MAX_CHARS).contains(&count) {
            return Err(DomainError::Invalid(format!(
                "password must have {} to {} characters",
                Self::MIN_CHARS,
                Self::MAX_CHARS
            )));
        }
        if raw.chars().any(char::is_control) {
            return Err(DomainError::Invalid(
                "password cannot contain control characters".into(),
            ));
        }
        Ok(Self(raw.to_owned()))
    }

    /// The secret itself, only for handing to Samba.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SmbPassword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SmbPassword(***)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_rules_count_characters() {
        assert!(SmbPassword::parse("1234567").is_err());
        assert!(SmbPassword::parse("12345678").is_ok());
        assert!(SmbPassword::parse(&"á".repeat(127)).is_ok());
        assert!(SmbPassword::parse(&"a".repeat(128)).is_err());
    }

    #[test]
    fn refuses_line_breaks_that_would_split_the_input() {
        assert!(SmbPassword::parse("secret12\nother123").is_err());
        assert!(SmbPassword::parse("secret12\r").is_err());
        assert!(SmbPassword::parse("secret12\0").is_err());
    }

    #[test]
    fn debug_hides_the_secret() {
        let p = SmbPassword::parse("hunter2hunter2").unwrap();
        assert!(!format!("{p:?}").contains("hunter2"));
    }
}
