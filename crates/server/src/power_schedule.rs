//! Runs the scheduled restart or shutdown. Wakes at the next run or once a
//! minute, whichever comes first, so schedule and time zone changes are seen.

use std::sync::Arc;
use std::time::Duration;

use lar_application::power::{GetPowerSchedule, RequestPowerAction};
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::power::PowerAction;
use time::OffsetDateTime;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// Longest sleep between two looks at the schedule.
const RECHECK: Duration = Duration::from_secs(60);

/// No scheduled action this soon after LarOS starts. A Raspberry Pi without an
/// RTC battery can boot with a clock minutes behind and would otherwise
/// restart again and again at the scheduled minute.
pub const BOOT_GRACE: Duration = Duration::from_secs(10 * 60);

/// A run noticed later than this (the machine was suspended, the clock
/// jumped ahead) is skipped instead of fired at an unexpected time.
const MISSED_AFTER: time::Duration = time::Duration::minutes(5);

/// Starts the schedule loop; it ends when `cancel` fires.
pub fn spawn(
    schedule: GetPowerSchedule,
    request: RequestPowerAction,
    clock: Arc<dyn Clock>,
    grace: Duration,
    cancel: CancellationToken,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let started = tokio::time::Instant::now();
        let mut last_fired: Option<OffsetDateTime> = None;
        // The run being waited for, kept across the minute-long sleeps so a
        // slow look at the schedule cannot step over it.
        let mut target: Option<(PowerAction, OffsetDateTime)> = None;
        loop {
            let now = OffsetDateTime::from(clock.now());
            // Due now by the wall clock (a clock set back during the sleep keeps it waiting).
            if let Some((action, at)) = target.filter(|(_, at)| now >= *at)
                && now - at <= MISSED_AFTER
                && last_fired != Some(at)
                && still_due(&schedule, action, at).await
            {
                last_fired = Some(at);
                if started.elapsed() < grace {
                    tracing::warn!(
                        action = action.as_str(),
                        "scheduled power action skipped: LarOS started less than ten minutes ago"
                    );
                } else {
                    fire(&request, action).await;
                }
            }
            match schedule.for_run(clock.now()).await {
                Ok(view) => target = view.next_run.map(|at| (view.schedule.action, at)),
                Err(e) => {
                    tracing::warn!(error = %e, "could not read the power schedule or the time zone");
                    target = None;
                }
            }
            // Sleep to the run when it is within a minute; otherwise look again in a minute.
            let now = OffsetDateTime::from(clock.now());
            let wait = target.map_or(RECHECK, |(_, at)| {
                Duration::try_from(at - now)
                    .unwrap_or(Duration::ZERO)
                    .min(RECHECK)
            });
            tokio::select! {
                () = cancel.cancelled() => break,
                () = tokio::time::sleep(wait) => {}
            }
        }
        tracing::debug!("power schedule stopped");
    })
}

/// True when the schedule still points at this run: it may have changed
/// while waiting. Read as of just before `at`, so `at` is the next run.
async fn still_due(schedule: &GetPowerSchedule, action: PowerAction, at: OffsetDateTime) -> bool {
    let before = at - time::Duration::SECOND;
    let still = matches!(
        schedule.for_run(before.into()).await,
        Ok(v) if v.next_run == Some(at) && v.schedule.action == action
    );
    if !still {
        tracing::info!("power schedule changed right before its run; skipped");
    }
    still
}

async fn fire(request: &RequestPowerAction, action: PowerAction) {
    match request.execute(action, true) {
        Ok(pending) => {
            tracing::warn!(action = action.as_str(), "running the scheduled power action");
            if let Err(e) = pending.run().await {
                tracing::error!(action = action.as_str(), error = %e, "scheduled power action failed");
            }
        }
        Err(DomainError::Conflict(_)) => {
            tracing::info!(
                action = action.as_str(),
                "scheduled power action skipped: another one is pending"
            );
        }
        Err(e) => tracing::error!(action = action.as_str(), error = %e, "scheduled power action refused"),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::SystemTime;

    use async_trait::async_trait;
    use lar_application::power::PowerActionGate;
    use lar_domain::power::{
        LocalOffset, PowerControl, PowerSchedule, PowerScheduleStore, Repeat, TimeOfDay,
    };
    use time::UtcOffset;

    use super::*;

    /// 2026-12-10T12:00:00Z.
    const START: u64 = 1_796_904_000;

    #[derive(Default)]
    struct Power(Mutex<Vec<PowerAction>>);

    impl Power {
        fn runs(&self) -> Vec<PowerAction> {
            self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
        }
    }

    #[async_trait]
    impl PowerControl for Power {
        async fn run(&self, action: PowerAction) -> Result<(), DomainError> {
            self.0.lock().unwrap_or_else(|e| e.into_inner()).push(action);
            Ok(())
        }
    }

    /// The schedule, read with an optional delay (a slow disk).
    #[derive(Default)]
    struct Store(Mutex<PowerSchedule>, Mutex<Duration>);

    #[async_trait]
    impl PowerScheduleStore for Store {
        async fn load(&self) -> Result<PowerSchedule, DomainError> {
            let delay = *self.1.lock().unwrap_or_else(|e| e.into_inner());
            tokio::time::sleep(delay).await;
            Ok(*self.0.lock().unwrap_or_else(|e| e.into_inner()))
        }
        async fn save(&self, s: &PowerSchedule) -> Result<(), DomainError> {
            *self.0.lock().unwrap_or_else(|e| e.into_inner()) = *s;
            Ok(())
        }
    }

    struct Utc;

    #[async_trait]
    impl LocalOffset for Utc {
        async fn offset(&self) -> Result<UtcOffset, DomainError> {
            Ok(UtcOffset::UTC)
        }
    }

    /// Wall time that follows tokio's (paused) clock, shifted by a number of
    /// seconds that a test can change (a clock being set).
    struct TokioClock(tokio::time::Instant, Mutex<i64>);

    impl TokioClock {
        fn shift(&self, secs: i64) {
            *self.1.lock().unwrap_or_else(|e| e.into_inner()) += secs;
        }
    }

    impl Clock for TokioClock {
        fn now(&self) -> SystemTime {
            let shift = *self.1.lock().unwrap_or_else(|e| e.into_inner());
            let base = SystemTime::UNIX_EPOCH + Duration::from_secs(START) + self.0.elapsed();
            if shift >= 0 {
                base + Duration::from_secs(shift.unsigned_abs())
            } else {
                base - Duration::from_secs(shift.unsigned_abs())
            }
        }
    }

    struct Setup {
        power: Arc<Power>,
        store: Arc<Store>,
        clock: Arc<TokioClock>,
        cancel: CancellationToken,
        task: JoinHandle<()>,
    }

    /// A daily restart at 12:30 UTC, thirty minutes after the start.
    async fn setup(grace: Duration) -> Setup {
        setup_with(grace, 0, Duration::ZERO).await
    }

    /// Like `setup`, with the clock `shift` seconds ahead and every schedule
    /// read taking `read_delay`.
    async fn setup_with(grace: Duration, shift: i64, read_delay: Duration) -> Setup {
        let power = Arc::new(Power::default());
        let store = Arc::new(Store::default());
        *store.1.lock().unwrap_or_else(|e| e.into_inner()) = read_delay;
        store
            .save(&PowerSchedule {
                enabled: true,
                action: PowerAction::Restart,
                repeat: Repeat::Daily,
                time: TimeOfDay::parse("12:30").unwrap_or_else(|e| panic!("{e}")),
            })
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        let clock = Arc::new(TokioClock(tokio::time::Instant::now(), Mutex::new(shift)));
        let get = GetPowerSchedule::new(store.clone(), Arc::new(Utc), clock.clone());
        let request = RequestPowerAction::new(power.clone(), PowerActionGate::default());
        let cancel = CancellationToken::new();
        let task = spawn(get, request, clock.clone(), grace, cancel.clone());
        Setup {
            power,
            store,
            clock,
            cancel,
            task,
        }
    }

    async fn stop(s: Setup) {
        s.cancel.cancel();
        s.task.await.unwrap_or_else(|e| panic!("{e}"));
    }

    #[tokio::test(start_paused = true)]
    async fn fires_once_at_the_scheduled_minute() {
        let s = setup(Duration::ZERO).await;
        tokio::time::sleep(Duration::from_secs(29 * 60 + 50)).await;
        assert!(s.power.runs().is_empty(), "not yet");
        tokio::time::sleep(Duration::from_secs(20)).await;
        assert_eq!(s.power.runs(), [PowerAction::Restart]);
        // An hour later nothing else happened (the slot stays taken, the next run is tomorrow).
        tokio::time::sleep(Duration::from_secs(3600)).await;
        assert_eq!(s.power.runs().len(), 1);
        stop(s).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_schedule_disabled_in_the_last_minute_does_not_fire() {
        let s = setup(Duration::ZERO).await;
        tokio::time::sleep(Duration::from_secs(29 * 60 + 30)).await;
        let mut off = s.store.load().await.unwrap_or_else(|e| panic!("{e}"));
        off.enabled = false;
        s.store.save(&off).await.unwrap_or_else(|e| panic!("{e}"));
        tokio::time::sleep(Duration::from_secs(120)).await;
        assert!(s.power.runs().is_empty());
        stop(s).await;
    }

    #[tokio::test(start_paused = true)]
    async fn nothing_fires_right_after_boot() {
        let s = setup(BOOT_GRACE + Duration::from_secs(3600)).await;
        tokio::time::sleep(Duration::from_secs(31 * 60)).await;
        assert!(s.power.runs().is_empty());
        stop(s).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_read_does_not_step_over_the_run() {
        // Starts at 12:00:03 and every read takes 2 s: one look lands 61 s
        // before 12:30, and its minute-long sleep ends after 12:30.
        let s = setup_with(Duration::ZERO, 3, Duration::from_secs(2)).await;
        tokio::time::sleep(Duration::from_secs(31 * 60)).await;
        assert_eq!(s.power.runs(), [PowerAction::Restart]);
        stop(s).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_clock_set_back_does_not_fire_early() {
        let s = setup(Duration::ZERO).await;
        tokio::time::sleep(Duration::from_secs(29 * 60 + 30)).await;
        // 12:29:30 becomes 12:20:30 while waiting for 12:30.
        s.clock.shift(-9 * 60);
        tokio::time::sleep(Duration::from_secs(60)).await;
        assert!(s.power.runs().is_empty(), "12:21:30 is not 12:30");
        tokio::time::sleep(Duration::from_secs(9 * 60)).await;
        assert_eq!(s.power.runs(), [PowerAction::Restart]);
        stop(s).await;
    }

    #[tokio::test(start_paused = true)]
    async fn stops_when_cancelled() {
        let s = setup(Duration::ZERO).await;
        tokio::time::sleep(Duration::from_secs(5)).await;
        stop(s).await;
    }
}
