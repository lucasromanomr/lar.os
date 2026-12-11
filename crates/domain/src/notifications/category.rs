use crate::DomainError;

/// Which part of the server a notification comes from; the center groups and
/// filters by it and picks the icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    System,
    Disks,
    Apps,
    Security,
    Updates,
    Backup,
    Tasks,
}

impl Category {
    /// Every category, in the order the UI lists them.
    pub const ALL: [Self; 7] = [
        Self::System,
        Self::Disks,
        Self::Apps,
        Self::Security,
        Self::Updates,
        Self::Backup,
        Self::Tasks,
    ];

    /// Stable name used in the database and on the wire.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Disks => "disks",
            Self::Apps => "apps",
            Self::Security => "security",
            Self::Updates => "updates",
            Self::Backup => "backup",
            Self::Tasks => "tasks",
        }
    }

    /// Reads [`Category::as_str`] back.
    pub fn parse(s: &str) -> Result<Self, DomainError> {
        Self::ALL
            .into_iter()
            .find(|c| c.as_str() == s)
            .ok_or_else(|| DomainError::Invalid(format!("unknown notification category {s:?}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        for c in Category::ALL {
            assert_eq!(Category::parse(c.as_str()).ok(), Some(c));
        }
        assert!(Category::parse("weather").is_err());
    }
}
