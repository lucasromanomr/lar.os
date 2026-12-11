use std::collections::HashMap;

use crate::apps::{AppId, AppStatus};

use super::{Automation, Readings, Trigger};

/// One check: the time and everything triggers look at.
#[derive(Debug, Clone)]
pub struct Moment {
    /// Unix seconds.
    pub now: i64,
    /// Local minutes since midnight.
    pub local_minute: u16,
    /// Local day of the week, 0 = Monday.
    pub weekday: u8,
    pub readings: Readings,
    pub apps: Vec<(AppId, AppStatus)>,
}

/// What the watch remembers about one automation between checks.
#[derive(Debug, Clone, Default)]
struct Memory {
    /// When `Every` started counting (first check after it was created or turned on).
    since: Option<i64>,
    /// When an `Above` reading first went over the limit.
    above_since: Option<i64>,
    /// An `Above` trigger already fired for this stretch over the limit.
    fired: bool,
    /// The app was running at the previous check.
    app_was_running: Option<bool>,
}

/// A daily time still counts on the next minute, so a check that slips past it does not miss it.
const DAILY_GRACE_MINUTES: u16 = 2;

/// Decides, check after check, which automations are due. Kept in memory: after a restart
/// `Every` counts from the last recorded run and `Above`/`AppDown` start watching afresh.
#[derive(Debug, Default)]
pub struct Watch {
    memory: HashMap<i64, Memory>,
}

impl Watch {
    /// Whether `a` should run at `m`. Call it once per automation per check, enabled or not,
    /// so a disabled one keeps its memory fresh and does not fire on old news when turned on.
    pub fn due(&mut self, a: &Automation, m: &Moment) -> bool {
        let mem = self.memory.entry(a.id).or_default();
        let fire = match &a.trigger {
            Trigger::Daily { minute, days } => {
                let late = (m.local_minute + 1440 - minute) % 1440;
                let recent = a
                    .last
                    .as_ref()
                    .is_some_and(|o| m.now - o.at < i64::from(DAILY_GRACE_MINUTES + 1) * 60);
                late < DAILY_GRACE_MINUTES && days.has(weekday_of(m, late)) && !recent
            }
            Trigger::Every { hours } => {
                let start = a.last.as_ref().map(|o| o.at).or(mem.since).unwrap_or(m.now);
                mem.since.get_or_insert(start);
                m.now - start >= i64::from(*hours) * 3600
            }
            Trigger::Above {
                metric,
                limit,
                minutes,
            } => match m.readings.of(*metric) {
                Some(v) if v > *limit => {
                    let since = *mem.above_since.get_or_insert(m.now);
                    // A few seconds of slack: checks are a minute apart, not exactly.
                    let held = m.now - since + 30 >= i64::from(*minutes) * 60;
                    let fire = held && !mem.fired;
                    mem.fired |= fire;
                    fire
                }
                _ => {
                    mem.above_since = None;
                    mem.fired = false;
                    false
                }
            },
            Trigger::AppDown { app } => {
                let now = m
                    .apps
                    .iter()
                    .find(|(id, _)| id == app)
                    .and_then(|(_, s)| running(*s));
                let fire = mem.app_was_running == Some(true) && now == Some(false);
                if now.is_some() {
                    mem.app_was_running = now;
                }
                fire
            }
        };
        if fire {
            mem.since = Some(m.now);
        }
        fire && a.enabled
    }

    /// Forgets automations that no longer exist.
    pub fn keep_only(&mut self, ids: &[i64]) {
        self.memory.retain(|id, _| ids.contains(id));
    }
}

/// The local weekday `late` minutes ago (yesterday when the time was just before midnight).
fn weekday_of(m: &Moment, late: u16) -> u8 {
    if late > m.local_minute {
        (m.weekday + 6) % 7
    } else {
        m.weekday
    }
}

/// Up, down, or not known (Docker not answering).
fn running(s: AppStatus) -> Option<bool> {
    match s {
        AppStatus::Running => Some(true),
        AppStatus::Unknown => None,
        _ => Some(false),
    }
}

#[cfg(test)]
#[path = "watch_tests.rs"]
mod tests;
