use time::{Date, Month, OffsetDateTime, UtcOffset};

use super::HourEnergy;
use crate::DomainError;

/// The window an energy chart covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnergyRange {
    /// 24 hourly points ending with the current hour.
    Day,
    /// 7 daily points ending with today.
    Week,
    /// 30 daily points ending with today.
    Month,
    /// 12 monthly points ending with this month.
    Year,
}

/// A half-open window `[start, end)` in Unix seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: i64,
    pub end: i64,
}

impl EnergyRange {
    /// Parses `day`, `week`, `month` or `year`.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw {
            "day" => Ok(Self::Day),
            "week" => Ok(Self::Week),
            "month" => Ok(Self::Month),
            "year" => Ok(Self::Year),
            _ => Err(DomainError::Invalid(format!(
                "{raw:?} is not a range (day, week, month or year)"
            ))),
        }
    }

    /// The wire word for this range.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Year => "year",
        }
    }

    /// The chart's points, oldest first. Hours follow UTC hours (the storage
    /// unit); days and months follow the local calendar at `offset`.
    pub fn spans(self, now: OffsetDateTime, offset: UtcOffset) -> Vec<Span> {
        match self {
            Self::Day => {
                let t = now.unix_timestamp();
                let hour = t - t.rem_euclid(3600);
                (0..24)
                    .rev()
                    .map(|k| {
                        let start = hour - k * 3600;
                        Span {
                            start,
                            end: start + 3600,
                        }
                    })
                    .collect()
            }
            Self::Week => days(now, offset, 7),
            Self::Month => days(now, offset, 30),
            Self::Year => months(now, offset, 12),
        }
    }
}

fn local_midnight(date: Date, offset: UtcOffset) -> i64 {
    date.midnight().assume_offset(offset).unix_timestamp()
}

/// `count` local days ending with today. Fixed offset, so every day is 24 hours.
fn days(now: OffsetDateTime, offset: UtcOffset, count: i64) -> Vec<Span> {
    let today = local_midnight(now.to_offset(offset).date(), offset);
    (0..count)
        .rev()
        .map(|k| {
            let start = today - k * 86_400;
            Span {
                start,
                end: start + 86_400,
            }
        })
        .collect()
}

/// `count` local calendar months ending with this month.
fn months(now: OffsetDateTime, offset: UtcOffset, count: usize) -> Vec<Span> {
    let local = now.to_offset(offset).date();
    let (mut year, mut month) = (local.year(), local.month());
    let mut firsts = Vec::with_capacity(count + 1);
    // Walk back to the oldest month, then forward collecting month starts.
    for _ in 1..count {
        if month == Month::January {
            year -= 1;
        }
        month = month.previous();
    }
    for _ in 0..=count {
        if let Ok(first) = Date::from_calendar_date(year, month, 1) {
            firsts.push(local_midnight(first, offset));
        }
        if month == Month::December {
            year += 1;
        }
        month = month.next();
    }
    firsts
        .windows(2)
        .map(|w| Span {
            start: w[0],
            end: w[1],
        })
        .collect()
}

/// Length of one stored energy row.
pub const HOUR_SECONDS: i64 = 3600;

/// Wh per span. Each hour is split over the spans it overlaps, as if used
/// evenly within the hour: a local midnight at :30 (UTC+05:30) gives half of
/// that hour to each day. Parts outside every span are ignored. `spans` must
/// be sorted and contiguous. Callers read hours from one hour before the first
/// span starts, so the hour that crosses into it is counted.
pub fn sum_into(spans: &[Span], hours: &[HourEnergy]) -> Vec<f64> {
    let mut totals = vec![0.0; spans.len()];
    for h in hours {
        let (start, end) = (h.hour_start, h.hour_start + HOUR_SECONDS);
        let first = spans.partition_point(|s| s.end <= start);
        for (i, span) in spans.iter().enumerate().skip(first) {
            if span.start >= end {
                break;
            }
            let overlap = span.end.min(end) - span.start.max(start);
            if overlap > 0 {
                #[allow(clippy::cast_precision_loss)] // at most 3600
                let share = overlap as f64 / HOUR_SECONDS as f64;
                totals[i] += h.wh * share;
            }
        }
    }
    totals
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn at(y: i32, mo: Month, d: u8, h: u8, mi: u8) -> OffsetDateTime {
        Date::from_calendar_date(y, mo, d)
            .unwrap()
            .with_hms(h, mi, 0)
            .unwrap()
            .assume_utc()
    }

    fn ts(t: OffsetDateTime) -> i64 {
        t.unix_timestamp()
    }

    #[test]
    fn parses_ranges() {
        for r in [
            EnergyRange::Day,
            EnergyRange::Week,
            EnergyRange::Month,
            EnergyRange::Year,
        ] {
            assert_eq!(EnergyRange::parse(r.as_str()).unwrap(), r);
        }
        assert!(EnergyRange::parse("decade").is_err());
    }

    #[test]
    fn day_is_24_hours_ending_with_the_current_one() {
        let spans = EnergyRange::Day.spans(at(2026, Month::December, 10, 15, 42), UtcOffset::UTC);
        assert_eq!(spans.len(), 24);
        assert_eq!(spans[23].start, ts(at(2026, Month::December, 10, 15, 0)));
        assert_eq!(spans[0].start, ts(at(2026, Month::December, 9, 16, 0)));
        assert!(spans.windows(2).all(|w| w[0].end == w[1].start));
    }

    #[test]
    fn week_and_month_follow_local_days() {
        let brt = UtcOffset::from_hms(-3, 0, 0).unwrap();
        // 02:00 UTC on the 10th is still the 9th in Sao Paulo.
        let now = at(2026, Month::December, 10, 2, 0);
        let week = EnergyRange::Week.spans(now, brt);
        assert_eq!(week.len(), 7);
        assert_eq!(week[6].start, ts(at(2026, Month::December, 9, 3, 0)));
        assert_eq!(week[6].end, ts(at(2026, Month::December, 10, 3, 0)));
        assert_eq!(week[0].start, ts(at(2026, Month::December, 3, 3, 0)));
        let month = EnergyRange::Month.spans(now, brt);
        assert_eq!(month.len(), 30);
        assert_eq!(month[29], week[6]);
        assert!(month.windows(2).all(|w| w[0].end == w[1].start));
    }

    #[test]
    fn year_is_twelve_calendar_months() {
        let spans = EnergyRange::Year.spans(at(2026, Month::March, 15, 12, 0), UtcOffset::UTC);
        assert_eq!(spans.len(), 12);
        assert_eq!(spans[0].start, ts(at(2025, Month::April, 1, 0, 0)));
        assert_eq!(spans[10].start, ts(at(2026, Month::February, 1, 0, 0)));
        assert_eq!(
            spans[10].end,
            ts(at(2026, Month::March, 1, 0, 0)),
            "28-day February"
        );
        assert_eq!(spans[11].end, ts(at(2026, Month::April, 1, 0, 0)));
        assert!(spans.windows(2).all(|w| w[0].end == w[1].start));
        // December rolls over to the next January.
        let dec = EnergyRange::Year.spans(at(2026, Month::December, 31, 23, 0), UtcOffset::UTC);
        assert_eq!(dec[0].start, ts(at(2026, Month::January, 1, 0, 0)));
        assert_eq!(dec[11].end, ts(at(2027, Month::January, 1, 0, 0)));
    }

    #[test]
    fn sums_hours_into_spans() {
        let spans = [
            Span { start: 0, end: 7200 },
            Span {
                start: 7200,
                end: 10_800,
            },
        ];
        let hours = [
            HourEnergy {
                hour_start: -3600,
                wh: 100.0,
            },
            HourEnergy {
                hour_start: 0,
                wh: 1.0,
            },
            HourEnergy {
                hour_start: 3600,
                wh: 2.0,
            },
            HourEnergy {
                hour_start: 7200,
                wh: 4.0,
            },
            HourEnergy {
                hour_start: 7200,
                wh: 0.5,
            },
            HourEnergy {
                hour_start: 10_800,
                wh: 100.0,
            },
        ];
        assert_eq!(sum_into(&spans, &hours), vec![3.0, 4.5]);
        assert_eq!(sum_into(&[], &hours), Vec::<f64>::new());
    }

    #[test]
    fn splits_an_hour_across_a_local_midnight() {
        // UTC+05:30: local midnight falls at :30 of a UTC hour.
        let ist = UtcOffset::from_hms(5, 30, 0).unwrap();
        let spans = EnergyRange::Week.spans(at(2026, Month::December, 10, 12, 0), ist);
        let midnight = spans[6].start;
        assert_eq!(midnight.rem_euclid(3600), 1800);
        // 60 W from 23:30 to 00:30 local, as one UTC hour, then 15 minutes more.
        let hours = [
            HourEnergy {
                hour_start: midnight - 1800,
                wh: 60.0,
            },
            HourEnergy {
                hour_start: midnight + 1800,
                wh: 15.0,
            },
        ];
        let wh = sum_into(&spans, &hours);
        assert_eq!((wh[5], wh[6]), (30.0, 45.0));
    }
}
