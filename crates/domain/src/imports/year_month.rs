use std::time::{SystemTime, UNIX_EPOCH};

use time::OffsetDateTime;

/// A calendar month, for `YYYY/MM` folders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct YearMonth {
    pub year: u16,
    /// 1 to 12.
    pub month: u8,
}

impl YearMonth {
    /// Checks the ranges: years 1900..=9999, months 1..=12.
    pub fn new(year: u16, month: u8) -> Option<Self> {
        ((1900..=9999).contains(&year) && (1..=12).contains(&month)).then_some(Self { year, month })
    }

    /// The UTC month of `t`; `None` before 1970 or past year 9999.
    pub fn of(t: SystemTime) -> Option<Self> {
        let secs = i64::try_from(t.duration_since(UNIX_EPOCH).ok()?.as_secs()).ok()?;
        let date = OffsetDateTime::from_unix_timestamp(secs).ok()?;
        Self::new(u16::try_from(date.year()).ok()?, u8::from(date.month()))
    }

    /// `2024/07`.
    pub fn folder(self) -> String {
        format!("{:04}/{:02}", self.year, self.month)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn months_from_times_and_folders() {
        let t = UNIX_EPOCH + Duration::from_secs(1_720_000_000); // 2024-07-03
        assert_eq!(YearMonth::of(t), YearMonth::new(2024, 7));
        assert_eq!(YearMonth::of(t).unwrap().folder(), "2024/07");
        assert_eq!(YearMonth::of(UNIX_EPOCH).unwrap().folder(), "1970/01");
        assert_eq!(YearMonth::new(2024, 13), None);
        assert_eq!(YearMonth::new(0, 1), None);
    }
}
