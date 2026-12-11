use crate::DomainError;
use crate::apps::AppId;

/// Days of the week an automation runs on: bit 0 is Monday, bit 6 Sunday.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weekdays(u8);

impl Weekdays {
    /// Every day.
    pub const ALL: Self = Self(0b111_1111);

    /// At least one day, only the seven week bits.
    pub fn new(bits: u8) -> Result<Self, DomainError> {
        if bits == 0 || bits > 0b111_1111 {
            return Err(DomainError::invalid(
                "automation_days_invalid",
                "pick at least one day",
            ));
        }
        Ok(Self(bits))
    }

    /// The raw bits, for storage.
    pub fn bits(self) -> u8 {
        self.0
    }

    /// Whether the day `from_monday` (0 = Monday ... 6 = Sunday) is included.
    pub fn has(self, from_monday: u8) -> bool {
        from_monday < 7 && self.0 & (1 << from_monday) != 0
    }
}

/// A reading an automation can watch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    /// Whole-machine CPU share, in percent.
    Cpu,
    /// Memory in use, in percent of the total.
    Memory,
    /// Highest temperature, in °C.
    Temperature,
    /// The fullest disk, in percent used.
    Disk,
}

impl Metric {
    /// The name used in the API and in storage.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Memory => "memory",
            Self::Temperature => "temperature",
            Self::Disk => "disk",
        }
    }

    /// Reads a name written by `as_str`.
    pub fn parse(s: &str) -> Result<Self, DomainError> {
        match s {
            "cpu" => Ok(Self::Cpu),
            "memory" => Ok(Self::Memory),
            "temperature" => Ok(Self::Temperature),
            "disk" => Ok(Self::Disk),
            _ => Err(DomainError::invalid(
                "automation_metric_invalid",
                "unknown reading",
            )),
        }
    }
}

/// When an automation runs.
#[derive(Debug, Clone, PartialEq)]
pub enum Trigger {
    /// At a local time of day (minutes since midnight) on some days.
    Daily { minute: u16, days: Weekdays },
    /// Every few hours, counted from the last run (or from when it was turned on).
    Every { hours: u8 },
    /// When a reading stays above a limit for some minutes; runs again only after it drops.
    Above { metric: Metric, limit: f32, minutes: u8 },
    /// When an app that was running stops or keeps restarting.
    AppDown { app: AppId },
}

impl Trigger {
    /// A daily time, checked.
    pub fn daily(minute: u16, days: Weekdays) -> Result<Self, DomainError> {
        if minute >= 24 * 60 {
            return Err(DomainError::invalid(
                "automation_time_invalid",
                "time must be within a day",
            ));
        }
        Ok(Self::Daily { minute, days })
    }

    /// A period of 1 to 168 hours (a week).
    pub fn every(hours: u8) -> Result<Self, DomainError> {
        if hours == 0 || hours > 168 {
            return Err(
                DomainError::invalid("automation_period_invalid", "period is 1 to 168 hours")
                    .with("max", 168),
            );
        }
        Ok(Self::Every { hours })
    }

    /// A limit that makes sense for the reading (0–100 % or 20–110 °C), held 1 to 60 minutes.
    pub fn above(metric: Metric, limit: f32, minutes: u8) -> Result<Self, DomainError> {
        let range = if metric == Metric::Temperature {
            20.0..=110.0
        } else {
            1.0..=100.0
        };
        if !range.contains(&limit) {
            return Err(DomainError::invalid(
                "automation_limit_invalid",
                "limit out of range",
            ));
        }
        if minutes == 0 || minutes > 60 {
            return Err(DomainError::invalid(
                "automation_minutes_invalid",
                "hold 1 to 60 minutes",
            ));
        }
        Ok(Self::Above {
            metric,
            limit,
            minutes,
        })
    }

    /// The app this trigger watches, if any.
    pub fn app(&self) -> Option<&AppId> {
        match self {
            Self::AppDown { app } => Some(app),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekdays_need_a_day() {
        assert!(Weekdays::new(0).is_err());
        assert!(Weekdays::new(0b1000_0000).is_err());
        let weekend = Weekdays::new(0b110_0000).unwrap();
        assert!(weekend.has(5) && weekend.has(6) && !weekend.has(0));
    }

    #[test]
    fn triggers_check_their_numbers() {
        assert!(Trigger::daily(1440, Weekdays::ALL).is_err());
        assert!(Trigger::every(0).is_err());
        assert!(Trigger::every(169).is_err());
        assert!(Trigger::above(Metric::Cpu, 101.0, 5).is_err());
        assert!(Trigger::above(Metric::Temperature, 101.0, 5).is_ok());
        assert_eq!(
            Trigger::above(Metric::Disk, 90.0, 0).unwrap_err().code(),
            Some("automation_minutes_invalid")
        );
    }
}
