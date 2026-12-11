use super::Level;
use crate::DomainError;

const DAY_MINUTES: u16 = 24 * 60;

/// A daily window, in the server's local time, when channels stay silent for
/// everything below [`Level::Critical`]. The center still records it all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuietHours {
    start: u16,
    end: u16,
}

impl QuietHours {
    /// `start` and `end` in minutes after midnight; a window may cross midnight
    /// (22:00 to 07:00). Equal ends are refused: that would be all day or never.
    pub fn new(start: u16, end: u16) -> Result<Self, DomainError> {
        if start >= DAY_MINUTES || end >= DAY_MINUTES || start == end {
            return Err(DomainError::invalid(
                "quiet_hours_invalid",
                "quiet hours need two different times of day",
            ));
        }
        Ok(Self { start, end })
    }

    pub fn start(self) -> u16 {
        self.start
    }

    pub fn end(self) -> u16 {
        self.end
    }

    /// Whether a notification at `level`, at `minute` of the local day, waits.
    pub fn holds(self, minute: u16, level: Level) -> bool {
        if level == Level::Critical {
            return false;
        }
        if self.start < self.end {
            (self.start..self.end).contains(&minute)
        } else {
            minute >= self.start || minute < self.end
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_across_midnight() {
        let q = QuietHours::new(22 * 60, 7 * 60).unwrap();
        assert!(q.holds(23 * 60, Level::Warning));
        assert!(q.holds(0, Level::Info));
        assert!(!q.holds(7 * 60, Level::Info));
        assert!(!q.holds(12 * 60, Level::Info));
        assert!(!q.holds(23 * 60, Level::Critical));
    }

    #[test]
    fn a_window_inside_the_day() {
        let q = QuietHours::new(13 * 60, 14 * 60).unwrap();
        assert!(q.holds(13 * 60 + 30, Level::Info));
        assert!(!q.holds(14 * 60, Level::Info));
    }

    #[test]
    fn refuses_empty_or_out_of_range_windows() {
        assert!(QuietHours::new(60, 60).is_err());
        assert!(QuietHours::new(0, DAY_MINUTES).is_err());
    }
}
