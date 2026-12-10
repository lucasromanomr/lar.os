use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::power::{PowerSchedule, PowerScheduleStore};

use super::{GetPowerSchedule, ScheduleView};

/// Use case: replace the power schedule. The background task picks the
/// change up within a minute and re-checks it right before firing.
#[derive(Clone)]
pub struct UpdatePowerSchedule {
    store: Arc<dyn PowerScheduleStore>,
    view: GetPowerSchedule,
}

impl std::fmt::Debug for UpdatePowerSchedule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdatePowerSchedule").finish_non_exhaustive()
    }
}

impl UpdatePowerSchedule {
    pub fn new(store: Arc<dyn PowerScheduleStore>, view: GetPowerSchedule) -> Self {
        Self { store, view }
    }

    /// Saves `schedule` and answers with it and its next run.
    pub async fn execute(&self, schedule: PowerSchedule) -> Result<ScheduleView, DomainError> {
        self.store.save(&schedule).await?;
        self.view.execute().await
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use lar_domain::power::{PowerAction, Repeat, TimeOfDay};
    use time::Weekday;

    use super::super::fakes::{FixedClock, FixedOffset, MemorySchedule};
    use super::*;

    #[tokio::test]
    async fn saves_and_answers_with_the_next_run() {
        let store = Arc::new(MemorySchedule::default());
        // Thursday 2026-12-10T12:00:00Z.
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_904_000);
        let view = GetPowerSchedule::new(
            store.clone(),
            Arc::new(FixedOffset::hours(0)),
            Arc::new(FixedClock(now)),
        );
        let update = UpdatePowerSchedule::new(store.clone(), view);
        let schedule = PowerSchedule {
            enabled: true,
            action: PowerAction::Restart,
            repeat: Repeat::Weekly(Weekday::Sunday),
            time: TimeOfDay::parse("04:00").unwrap(),
        };
        let saved = update.execute(schedule).await.unwrap();
        assert_eq!(store.load().await.unwrap(), schedule);
        // Sunday the 13th at 04:00Z.
        assert_eq!(
            saved.next_run.unwrap().unix_timestamp(),
            1_796_904_000 + 2 * 86_400 + 16 * 3600
        );
    }
}
