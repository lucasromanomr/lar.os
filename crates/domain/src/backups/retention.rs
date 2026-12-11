use crate::DomainError;

/// How many copies of each item a plan keeps (restic's `--keep-*` options).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retention {
    pub last: u16,
    pub daily: u16,
    pub weekly: u16,
    pub monthly: u16,
}

impl Retention {
    pub const MAX: u16 = 100;

    /// Each value 0..=100 and at least one above 0, so a plan never deletes
    /// every copy it made.
    pub fn new(last: u16, daily: u16, weekly: u16, monthly: u16) -> Result<Self, DomainError> {
        let all = [last, daily, weekly, monthly];
        if all.iter().any(|&n| n > Self::MAX) {
            return Err(DomainError::invalid(
                "backup_retention_too_long",
                "keep at most 100 copies of each kind",
            )
            .with("max", Self::MAX));
        }
        if all.iter().all(|&n| n == 0) {
            return Err(DomainError::invalid(
                "backup_retention_empty",
                "keep at least one copy",
            ));
        }
        Ok(Self {
            last,
            daily,
            weekly,
            monthly,
        })
    }
}

impl Default for Retention {
    /// The last 3, then 7 daily, 4 weekly and 6 monthly copies.
    fn default() -> Self {
        Self {
            last: 3,
            daily: 7,
            weekly: 4,
            monthly: 6,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_at_least_one_copy() {
        assert_eq!(
            Retention::new(0, 0, 0, 0).unwrap_err().code(),
            Some("backup_retention_empty")
        );
        assert_eq!(
            Retention::new(0, 101, 0, 0).unwrap_err().code(),
            Some("backup_retention_too_long")
        );
        assert!(Retention::new(1, 0, 0, 0).is_ok());
    }
}
