use std::fmt;

use async_trait::async_trait;

use crate::DomainError;

/// Name of the folder a factory reset keeps the old state in, such as
/// `factory-reset-20261210T235959Z`. Only ASCII letters, digits and `-`, so it
/// is always one plain path component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupName(String);

impl BackupName {
    /// Longest name accepted; the real ones are 29 characters.
    const MAX_LEN: usize = 64;

    /// Checks `raw`; it comes back from disk, so it is not trusted.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let ok = !raw.is_empty()
            && raw.len() <= Self::MAX_LEN
            && raw.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
        if !ok {
            return Err(DomainError::Invalid(format!("bad backup name {raw:?}")));
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for BackupName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What happens to the old state once LarOS started over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OldState {
    /// Kept in its backup folder, so the reset can be undone by hand.
    Keep,
    /// Erased, with every earlier factory reset backup: the machine changes hands.
    Erase,
}

/// Port: arranges for LarOS's state to be backed up and erased on the next
/// start, when nothing holds the database open.
#[async_trait]
pub trait ResetStager: Send + Sync {
    /// Marks the reset as pending and returns the backup folder it will use. With
    /// [`OldState::Erase`] that folder is gone again once the reset is done.
    /// From here on, the next start resets, whatever else happens.
    async fn stage(&self, old: OldState) -> Result<BackupName, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_one_plain_path_component() {
        assert!(BackupName::parse("factory-reset-20261210T235959Z").is_ok());
        for bad in ["", "..", "a/b", "a b", "../x", "é", &"a".repeat(65)] {
            assert!(BackupName::parse(bad).is_err(), "{bad:?}");
        }
    }
}
