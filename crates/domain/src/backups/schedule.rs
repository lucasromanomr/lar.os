//! A plan's own timetable, and the freshness check a restore test makes.

use std::time::{Duration, SystemTime};

use time::{OffsetDateTime, PrimitiveDateTime, UtcOffset};

use super::{Snapshot, Subject};
use crate::power::{Repeat, TimeOfDay};

/// When a plan runs by itself, in the server's local time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupSchedule {
    pub enabled: bool,
    pub repeat: Repeat,
    pub time: TimeOfDay,
}

impl Default for BackupSchedule {
    /// Off; when turned on without changes, every day at 03:00.
    fn default() -> Self {
        Self {
            enabled: false,
            repeat: Repeat::Daily,
            time: TimeOfDay::on_the_hour(3),
        }
    }
}

impl BackupSchedule {
    /// The newest scheduled moment at or before `now`; `None` when off.
    pub fn last_occurrence(&self, now: OffsetDateTime, offset: UtcOffset) -> Option<OffsetDateTime> {
        self.occurrence(now, offset, false)
    }

    /// The first scheduled moment strictly after `now`; `None` when off.
    pub fn next_occurrence(&self, now: OffsetDateTime, offset: UtcOffset) -> Option<OffsetDateTime> {
        self.occurrence(now, offset, true)
    }

    /// Walks day by day from today, forwards or backwards; eight days always
    /// hold a match for daily and weekly repeats.
    fn occurrence(&self, now: OffsetDateTime, offset: UtcOffset, forward: bool) -> Option<OffsetDateTime> {
        if !self.enabled {
            return None;
        }
        let mut date = now.to_offset(offset).date();
        for _ in 0..8 {
            let candidate = PrimitiveDateTime::new(date, self.time.as_time()).assume_offset(offset);
            let day_matches = match self.repeat {
                Repeat::Daily => true,
                Repeat::Weekly(day) => date.weekday() == day,
            };
            let side = if forward {
                candidate > now
            } else {
                candidate <= now
            };
            if day_matches && side {
                return Some(candidate.to_offset(UtcOffset::UTC));
            }
            date = if forward {
                date.next_day()?
            } else {
                date.previous_day()?
            };
        }
        None
    }

    /// Whether a run is owed: the newest scheduled moment came after `since`
    /// (when the schedule was set) and after the last run started. A moment missed while the
    /// server was off is caught up at the next look.
    pub fn is_due(
        &self,
        since: SystemTime,
        last_started: Option<SystemTime>,
        now: SystemTime,
        offset: UtcOffset,
    ) -> bool {
        let Some(occurrence) = self.last_occurrence(OffsetDateTime::from(now), offset) else {
            return false;
        };
        let occurrence = SystemTime::from(occurrence);
        occurrence >= since && last_started.is_none_or(|started| started < occurrence)
    }

    /// How old a copy may be before a restore test calls it stale: the gap
    /// between runs plus a day of slack.
    pub fn max_age(&self) -> Option<Duration> {
        let days = match (self.enabled, self.repeat) {
            (false, _) => return None,
            (true, Repeat::Daily) => 2,
            (true, Repeat::Weekly(_)) => 8,
        };
        Some(Duration::from_secs(days * 24 * 60 * 60))
    }
}

/// The items whose newest copy is missing or older than `max_age`.
pub fn stale_items(
    subjects: &[Subject],
    snapshots: &[Snapshot],
    now: SystemTime,
    max_age: Option<Duration>,
) -> Vec<Subject> {
    subjects
        .iter()
        .filter(|subject| {
            let newest = snapshots
                .iter()
                .filter(|s| &s.subject == *subject)
                .map(|s| s.time)
                .max();
            match (newest, max_age) {
                (None, _) => true,
                (Some(_), None) => false,
                (Some(time), Some(age)) => now.duration_since(time).unwrap_or_default() > age,
            }
        })
        .cloned()
        .collect()
}

#[cfg(test)]
#[path = "schedule_tests.rs"]
mod tests;
