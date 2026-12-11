use std::time::{Duration, SystemTime};

use crate::DomainError;

/// How long a new token lasts: whole days from 1 to 365, or until revoked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApiTokenLifetime(Option<u16>);

impl ApiTokenLifetime {
    /// Longest lifetime with an end date, in days.
    pub const MAX_DAYS: u16 = 365;

    /// `None` for a token that never expires.
    pub fn days(days: Option<u16>) -> Result<Self, DomainError> {
        match days {
            Some(d) if d == 0 || d > Self::MAX_DAYS => Err(DomainError::invalid(
                "api_token_lifetime",
                "token lifetime must be 1 to 365 days",
            )
            .with("max", Self::MAX_DAYS)),
            _ => Ok(Self(days)),
        }
    }

    /// When a token created at `now` stops working.
    pub fn expires_at(self, now: SystemTime) -> Option<SystemTime> {
        self.0
            .map(|d| now + Duration::from_secs(u64::from(d) * 24 * 60 * 60))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_year_at_most() {
        assert!(ApiTokenLifetime::days(Some(0)).is_err());
        assert!(ApiTokenLifetime::days(Some(366)).is_err());
        let now = SystemTime::UNIX_EPOCH;
        let week = ApiTokenLifetime::days(Some(7)).unwrap();
        assert_eq!(week.expires_at(now), Some(now + Duration::from_secs(7 * 86_400)));
        assert_eq!(ApiTokenLifetime::days(None).unwrap().expires_at(now), None);
    }
}
