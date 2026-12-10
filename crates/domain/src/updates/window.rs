//! When automatic installs may run: at night, local time.

use time::OffsetDateTime;

/// Between 03:00 and 05:00 (exclusive) on the machine's local clock, when
/// a restart disturbs nobody.
pub fn in_install_window(local: OffsetDateTime) -> bool {
    (3..5).contains(&local.hour())
}

/// Whether the background task should install now.
pub fn auto_install_due(auto_install: bool, update_available: bool, local: OffsetDateTime) -> bool {
    auto_install && update_available && in_install_window(local)
}

#[cfg(test)]
mod tests {
    use time::{Date, Month, Time, UtcOffset};

    use super::*;

    fn at(hour: u8, minute: u8) -> OffsetDateTime {
        let date = Date::from_calendar_date(2026, Month::December, 10).unwrap_or_else(|e| panic!("{e}"));
        let time = Time::from_hms(hour, minute, 0).unwrap_or_else(|e| panic!("{e}"));
        date.with_time(time)
            .assume_offset(UtcOffset::from_hms(-3, 0, 0).unwrap_or_else(|e| panic!("{e}")))
    }

    #[test]
    fn the_window_is_three_to_five_local() {
        assert!(!in_install_window(at(2, 59)));
        assert!(in_install_window(at(3, 0)));
        assert!(in_install_window(at(4, 59)));
        assert!(!in_install_window(at(5, 0)));
        assert!(!in_install_window(at(15, 30)));
    }

    #[test]
    fn needs_the_switch_and_a_newer_version() {
        assert!(auto_install_due(true, true, at(3, 30)));
        assert!(!auto_install_due(false, true, at(3, 30)));
        assert!(!auto_install_due(true, false, at(3, 30)));
        assert!(!auto_install_due(true, true, at(12, 0)));
    }
}
