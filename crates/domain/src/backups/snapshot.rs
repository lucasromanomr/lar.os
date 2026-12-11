use std::fmt;
use std::time::SystemTime;

use super::Subject;
use crate::DomainError;

/// A restic snapshot id: 8 to 64 lowercase hex characters (the short or full form).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SnapshotId(String);

impl SnapshotId {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let hex = raw
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if !(8..=64).contains(&raw.len()) || !hex {
            return Err(DomainError::Invalid(format!("{raw:?} is not a snapshot id")));
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SnapshotId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One copy of one item in a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub id: SnapshotId,
    pub subject: Subject,
    pub time: SystemTime,
    /// The absolute paths it holds, as copied.
    pub paths: Vec<String>,
    /// Bytes of the copied files, when restic reports it (0.17 and later).
    pub size_bytes: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_hex() {
        assert!(SnapshotId::parse("1a2b3c4d").is_ok());
        assert!(SnapshotId::parse("1a2b3c4").is_err());
        assert!(SnapshotId::parse("../../etc").is_err());
        assert!(SnapshotId::parse("1A2B3C4D").is_err());
    }
}
