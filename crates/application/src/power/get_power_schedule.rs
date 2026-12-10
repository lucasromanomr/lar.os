use std::sync::Arc;
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::power::{LocalOffset, PowerSchedule, PowerScheduleStore, next_run};
use time::{OffsetDateTime, UtcOffset};

/// The schedule as shown to the user, with when it fires next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScheduleView {
    pub schedule: PowerSchedule,
    /// Next run in UTC; `None` when disabled.
    pub next_run: Option<OffsetDateTime>,
    /// The server's offset from UTC used for `next_run`.
    pub utc_offset: UtcOffset,
}

/// Use case: read the power schedule and compute its next run.
#[derive(Clone)]
pub struct GetPowerSchedule {
    store: Arc<dyn PowerScheduleStore>,
    offset: Arc<dyn LocalOffset>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for GetPowerSchedule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetPowerSchedule").finish_non_exhaustive()
    }
}

impl GetPowerSchedule {
    pub fn new(
        store: Arc<dyn PowerScheduleStore>,
        offset: Arc<dyn LocalOffset>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self { store, offset, clock }
    }

    /// The schedule and its next run after the current time.
    pub async fn execute(&self) -> Result<ScheduleView, DomainError> {
        self.at(self.clock.now()).await
    }

    /// The schedule and its next run strictly after `now`. For showing: a
    /// broken offset source falls back to UTC rather than hide the schedule.
    pub async fn at(&self, now: SystemTime) -> Result<ScheduleView, DomainError> {
        let utc_offset = self.offset.offset().await.unwrap_or_else(|e| {
            tracing::warn!(error = %e, "could not read the local UTC offset, using UTC");
            UtcOffset::UTC
        });
        self.view(now, utc_offset).await
    }

    /// Like [`Self::at`], for running the action: an unknown offset is an
    /// error, so nothing restarts or shuts down at a guessed local time.
    pub async fn for_run(&self, now: SystemTime) -> Result<ScheduleView, DomainError> {
        let utc_offset = self.offset.offset().await?;
        self.view(now, utc_offset).await
    }

    async fn view(&self, now: SystemTime, utc_offset: UtcOffset) -> Result<ScheduleView, DomainError> {
        let schedule = self.store.load().await?;
        Ok(ScheduleView {
            schedule,
            next_run: next_run(&schedule, OffsetDateTime::from(now), utc_offset),
            utc_offset,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lar_domain::power::{PowerAction, Repeat, TimeOfDay};

    use super::super::fakes::{FixedClock, FixedOffset, MemorySchedule};
    use super::*;

    #[tokio::test]
    async fn computes_the_next_run_in_local_time() {
        let store = Arc::new(MemorySchedule::default());
        let schedule = PowerSchedule {
            enabled: true,
            action: PowerAction::Shutdown,
            repeat: Repeat::Daily,
            time: TimeOfDay::parse("23:30").unwrap(),
        };
        store.save(&schedule).await.unwrap();
        // 2026-12-10T12:00:00Z, server at UTC-3 -> 23:30 local is 02:30Z on the 11th.
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_904_000);
        let get = GetPowerSchedule::new(store, Arc::new(FixedOffset::hours(-3)), Arc::new(FixedClock(now)));
        let view = get.execute().await.unwrap();
        assert_eq!(view.schedule, schedule);
        assert_eq!(view.utc_offset.whole_hours(), -3);
        assert_eq!(
            view.next_run.unwrap().unix_timestamp(),
            1_796_904_000 + 14 * 3600 + 1800
        );
    }

    #[tokio::test]
    async fn disabled_by_default_and_falls_back_to_utc() {
        let get = GetPowerSchedule::new(
            Arc::new(MemorySchedule::default()),
            Arc::new(FixedOffset::broken()),
            Arc::new(FixedClock(SystemTime::UNIX_EPOCH)),
        );
        let view = get.execute().await.unwrap();
        assert!(!view.schedule.enabled);
        assert_eq!(view.next_run, None);
        assert_eq!(view.utc_offset, UtcOffset::UTC);
        // Never to run an action at a guessed time.
        assert!(get.for_run(SystemTime::UNIX_EPOCH).await.is_err());
    }
}
