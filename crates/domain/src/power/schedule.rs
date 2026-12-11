use std::fmt;

use time::{OffsetDateTime, PrimitiveDateTime, Time, UtcOffset, Weekday};

use super::PowerAction;
use crate::DomainError;

/// A wall-clock time of day, to the minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeOfDay {
    hour: u8,
    minute: u8,
}

impl TimeOfDay {
    /// Builds a time; hour 0..=23, minute 0..=59.
    pub fn new(hour: u8, minute: u8) -> Result<Self, DomainError> {
        if hour > 23 || minute > 59 {
            return Err(DomainError::Invalid(format!(
                "{hour}:{minute} is not a time of day"
            )));
        }
        Ok(Self { hour, minute })
    }

    /// Parses `HH:MM` (24 hours, two digits each).
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let invalid = || DomainError::Invalid(format!("{raw:?} is not a time of day (HH:MM)"));
        let (h, m) = raw.split_once(':').ok_or_else(invalid)?;
        let two_digits = |s: &str| s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit());
        if !two_digits(h) || !two_digits(m) {
            return Err(invalid());
        }
        let hour = h.parse().map_err(|_| invalid())?;
        let minute = m.parse().map_err(|_| invalid())?;
        Self::new(hour, minute).map_err(|_| invalid())
    }

    /// Minutes since midnight, 0..1440.
    pub fn minute_of_day(self) -> u16 {
        u16::from(self.hour) * 60 + u16::from(self.minute)
    }

    /// The inverse of `minute_of_day`.
    pub fn from_minute_of_day(minutes: u16) -> Result<Self, DomainError> {
        let hour = u8::try_from(minutes / 60).map_err(|_| DomainError::Invalid("minute of day".into()))?;
        let minute = u8::try_from(minutes % 60).map_err(|_| DomainError::Invalid("minute of day".into()))?;
        Self::new(hour, minute)
    }

    /// A whole hour, for defaults; hours past 23 wrap around the day.
    pub(crate) const fn on_the_hour(hour: u8) -> Self {
        Self {
            hour: hour % 24,
            minute: 0,
        }
    }

    pub(crate) fn as_time(self) -> Time {
        Time::from_hms(self.hour, self.minute, 0).unwrap_or(Time::MIDNIGHT)
    }
}

impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.hour, self.minute)
    }
}

/// How often the scheduled action repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Daily,
    Weekly(Weekday),
}

/// The one scheduled restart or shutdown, in the server's local time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerSchedule {
    pub enabled: bool,
    pub action: PowerAction,
    pub repeat: Repeat,
    pub time: TimeOfDay,
}

impl Default for PowerSchedule {
    /// Disabled; when turned on without changes, a daily restart at 04:00.
    fn default() -> Self {
        Self {
            enabled: false,
            action: PowerAction::Restart,
            repeat: Repeat::Daily,
            time: TimeOfDay { hour: 4, minute: 0 },
        }
    }
}

/// When `schedule` fires next, strictly after `now`, using `offset` as the
/// server's distance from UTC. `None` when the schedule is disabled.
///
/// Works on fixed offsets: the local candidate is built with the offset of
/// "now" and converted back to UTC, so no time zone database is involved.
pub fn next_run(schedule: &PowerSchedule, now: OffsetDateTime, offset: UtcOffset) -> Option<OffsetDateTime> {
    if !schedule.enabled {
        return None;
    }
    let mut date = now.to_offset(offset).date();
    // Today plus seven days always holds a match for daily and weekly repeats.
    for _ in 0..8 {
        let candidate = PrimitiveDateTime::new(date, schedule.time.as_time()).assume_offset(offset);
        let day_matches = match schedule.repeat {
            Repeat::Daily => true,
            Repeat::Weekly(day) => date.weekday() == day,
        };
        if day_matches && candidate > now {
            return Some(candidate.to_offset(UtcOffset::UTC));
        }
        date = date.next_day()?;
    }
    None
}

/// Parses an English weekday name in lowercase, such as `sunday`.
pub fn parse_weekday(raw: &str) -> Result<Weekday, DomainError> {
    WEEKDAYS
        .iter()
        .find(|(name, _)| *name == raw)
        .map(|(_, day)| *day)
        .ok_or_else(|| DomainError::Invalid(format!("{raw:?} is not a weekday (monday..sunday)")))
}

/// The lowercase English name of `day`.
pub fn weekday_name(day: Weekday) -> &'static str {
    WEEKDAYS
        .iter()
        .find(|(_, d)| *d == day)
        .map_or("monday", |(name, _)| name)
}

const WEEKDAYS: [(&str, Weekday); 7] = [
    ("monday", Weekday::Monday),
    ("tuesday", Weekday::Tuesday),
    ("wednesday", Weekday::Wednesday),
    ("thursday", Weekday::Thursday),
    ("friday", Weekday::Friday),
    ("saturday", Weekday::Saturday),
    ("sunday", Weekday::Sunday),
];

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use time::{Date, Month};

    use super::*;

    fn at(y: i32, mo: Month, d: u8, h: u8, mi: u8, s: u8) -> OffsetDateTime {
        Date::from_calendar_date(y, mo, d)
            .unwrap()
            .with_hms(h, mi, s)
            .unwrap()
            .assume_utc()
    }

    fn schedule(repeat: Repeat, time: &str) -> PowerSchedule {
        PowerSchedule {
            enabled: true,
            action: PowerAction::Restart,
            repeat,
            time: TimeOfDay::parse(time).unwrap(),
        }
    }

    #[test]
    fn parses_times_strictly() {
        assert_eq!(TimeOfDay::parse("04:05").unwrap().to_string(), "04:05");
        assert_eq!(TimeOfDay::parse("23:59").unwrap().minute_of_day(), 1439);
        for bad in [
            "4:05", "24:00", "12:60", "12-00", "1200", "", "ab:cd", "+1:00", "12:00:00",
        ] {
            assert!(TimeOfDay::parse(bad).is_err(), "{bad}");
        }
        for m in [0, 1, 719, 1439] {
            assert_eq!(TimeOfDay::from_minute_of_day(m).unwrap().minute_of_day(), m);
        }
        assert!(TimeOfDay::from_minute_of_day(1440).is_err());
    }

    #[test]
    fn disabled_never_runs() {
        let s = PowerSchedule::default();
        assert_eq!(
            next_run(&s, at(2026, Month::December, 10, 12, 0, 0), UtcOffset::UTC),
            None
        );
    }

    #[test]
    fn daily_later_today_or_tomorrow() {
        let s = schedule(Repeat::Daily, "04:00");
        let utc = UtcOffset::UTC;
        assert_eq!(
            next_run(&s, at(2026, Month::December, 10, 3, 59, 59), utc),
            Some(at(2026, Month::December, 10, 4, 0, 0))
        );
        // Exactly at the time: strictly after, so tomorrow.
        assert_eq!(
            next_run(&s, at(2026, Month::December, 10, 4, 0, 0), utc),
            Some(at(2026, Month::December, 11, 4, 0, 0))
        );
        // Year rollover.
        assert_eq!(
            next_run(&s, at(2026, Month::December, 31, 5, 0, 0), utc),
            Some(at(2027, Month::January, 1, 4, 0, 0))
        );
    }

    #[test]
    fn uses_the_local_offset() {
        // 04:00 in Sao Paulo (UTC-3) is 07:00 UTC.
        let s = schedule(Repeat::Daily, "04:00");
        let brt = UtcOffset::from_hms(-3, 0, 0).unwrap();
        // 02:00 UTC is still 23:00 of the previous local day.
        assert_eq!(
            next_run(&s, at(2026, Month::December, 10, 2, 0, 0), brt),
            Some(at(2026, Month::December, 10, 7, 0, 0))
        );
        assert_eq!(
            next_run(&s, at(2026, Month::December, 10, 7, 0, 1), brt),
            Some(at(2026, Month::December, 11, 7, 0, 0))
        );
        // India, half-hour offset: 00:30 local is 19:00 UTC the day before.
        let ist = UtcOffset::from_hms(5, 30, 0).unwrap();
        let s = schedule(Repeat::Daily, "00:30");
        assert_eq!(
            next_run(&s, at(2026, Month::December, 10, 12, 0, 0), ist),
            Some(at(2026, Month::December, 10, 19, 0, 0))
        );
    }

    #[test]
    fn weekly_finds_the_right_day() {
        // 2026-12-10 is a Thursday.
        let utc = UtcOffset::UTC;
        let sunday = schedule(Repeat::Weekly(Weekday::Sunday), "04:00");
        assert_eq!(
            next_run(&sunday, at(2026, Month::December, 10, 12, 0, 0), utc),
            Some(at(2026, Month::December, 13, 4, 0, 0))
        );
        let thursday = schedule(Repeat::Weekly(Weekday::Thursday), "04:00");
        assert_eq!(
            next_run(&thursday, at(2026, Month::December, 10, 3, 0, 0), utc),
            Some(at(2026, Month::December, 10, 4, 0, 0))
        );
        // Already past today's slot: a full week later.
        assert_eq!(
            next_run(&thursday, at(2026, Month::December, 10, 4, 0, 0), utc),
            Some(at(2026, Month::December, 17, 4, 0, 0))
        );
    }

    #[test]
    fn weekly_uses_the_local_weekday() {
        // Sunday 22:00 in UTC-3 is Monday 01:00 UTC: the local day counts.
        let brt = UtcOffset::from_hms(-3, 0, 0).unwrap();
        let s = schedule(Repeat::Weekly(Weekday::Sunday), "22:00");
        assert_eq!(
            next_run(&s, at(2026, Month::December, 10, 12, 0, 0), brt),
            Some(at(2026, Month::December, 14, 1, 0, 0))
        );
    }

    #[test]
    fn weekday_names_round_trip() {
        for (name, day) in WEEKDAYS {
            assert_eq!(parse_weekday(name).unwrap(), day);
            assert_eq!(weekday_name(day), name);
        }
        assert!(parse_weekday("Sunday").is_err());
        assert!(parse_weekday("sun").is_err());
    }
}
