use std::fmt;

use crate::DomainError;

/// The key every copy of a plan is encrypted with. Never printed: `Debug`
/// shows a placeholder, and only the restic adapter reads the text.
#[derive(Clone, PartialEq, Eq)]
pub struct BackupPassword(String);

impl BackupPassword {
    pub const MIN_CHARS: usize = 12;
    pub const MAX_CHARS: usize = 256;

    /// At least 12 and at most 256 characters, no control characters.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let count = raw.chars().count();
        if !(Self::MIN_CHARS..=Self::MAX_CHARS).contains(&count) || raw.chars().any(char::is_control) {
            return Err(DomainError::invalid(
                "backup_password_too_short",
                "the backup password must have 12 to 256 characters",
            )
            .with("min", Self::MIN_CHARS));
        }
        Ok(Self(raw.to_owned()))
    }

    /// The secret itself, for the adapter that hands it to restic.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for BackupPassword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BackupPassword(***)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_twelve_characters() {
        assert_eq!(
            BackupPassword::parse("short").unwrap_err().code(),
            Some("backup_password_too_short")
        );
        assert!(BackupPassword::parse("twelve chars").is_ok());
        assert!(BackupPassword::parse("with a tab\there").is_err());
    }

    #[test]
    fn never_shows_the_secret() {
        let p = BackupPassword::parse("correct horse battery").unwrap();
        assert!(!format!("{p:?}").contains("horse"));
    }
}
