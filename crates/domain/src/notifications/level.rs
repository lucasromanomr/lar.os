use crate::DomainError;

/// How much a notification matters. Channels send only from a chosen level up,
/// and quiet hours hold back everything below [`Level::Critical`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    Info,
    Warning,
    Critical,
}

impl Level {
    /// Stable name used in the database and on the wire.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Critical => "critical",
        }
    }

    /// Reads [`Level::as_str`] back.
    pub fn parse(s: &str) -> Result<Self, DomainError> {
        match s {
            "info" => Ok(Self::Info),
            "warning" => Ok(Self::Warning),
            "critical" => Ok(Self::Critical),
            _ => Err(DomainError::Invalid(format!("unknown notification level {s:?}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_order_and_round_trip() {
        assert!(Level::Info < Level::Warning && Level::Warning < Level::Critical);
        for l in [Level::Info, Level::Warning, Level::Critical] {
            assert_eq!(Level::parse(l.as_str()).ok(), Some(l));
        }
        assert!(Level::parse("loud").is_err());
    }
}
