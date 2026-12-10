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
        loop {
            let now = OffsetDateTime::from(clock.now());
            let due = match schedule.at(clock.now()).await {
                Ok(view) => view.next_run.map(|at| (view.schedule.action, at)),
                Err(e) => {
                    tracing::warn!(error = %e, "could not read the power schedule");
                    None
                }
            };
            // Sleep to the run when it is within a minute; otherwise look again in a minute.
            let (wait, due) = match due {
                Some((action, at)) => {
                    let until = Duration::try_from(at - now).unwrap_or(Duration::ZERO);
                    if until <= RECHECK {
                        (until, Some((action, at)))
                    } else {
                        (RECHECK, None)
                    }
                }
                None => (RECHECK, None),
            };
            tokio::select! {
                () = cancel.cancelled() => break,
                () = tokio::time::sleep(wait) => {}
            }
            let Some((action, at)) = due else { continue };
            if last_fired == Some(at) {
                continue;
            }
            // The schedule may have changed during the sleep: fire only if it still points here.
            let before = at - time::Duration::SECOND;
            let still = schedule
                .at(before.into())
                .await
                .ok()
                .and_then(|v| (v.next_run == Some(at) && v.schedule.action == action).then_some(()));
            if still.is_none() {
                tracing::info!("power schedule changed right before its run; skipped");
                continue;
            }
            last_fired = Some(at);
            if started.elapsed() < grace {
                tracing::warn!(
                    action = action.as_str(),
                    "scheduled power action skipped: LarOS started less than ten minutes ago"
                );
                continue;
            }
            fire(&request, action).await;
        }
        tracing::debug!("power schedule stopped");
    })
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

    #[derive(Default)]
    struct Store(Mutex<PowerSchedule>);

    #[async_trait]
    impl PowerScheduleStore for Store {
        async fn load(&self) -> Result<PowerSchedule, DomainError> {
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

    /// Wall time that follows tokio's (paused) clock.
    struct TokioClock(tokio::time::Instant);

    impl Clock for TokioClock {
        fn now(&self) -> SystemTime {
            SystemTime::UNIX_EPOCH + Duration::from_secs(START) + self.0.elapsed()
        }
    }

    struct Setup {
        power: Arc<Power>,
        store: Arc<Store>,
        cancel: CancellationToken,
        task: JoinHandle<()>,
    }

    /// A daily restart at 12:30 UTC, thirty minutes after the start.
    async fn setup(grace: Duration) -> Setup {
        let power = Arc::new(Power::default());
        let store = Arc::new(Store::default());
        store
            .save(&PowerSchedule {
                enabled: true,
                action: PowerAction::Restart,
                repeat: Repeat::Daily,
                time: TimeOfDay::parse("12:30").unwrap_or_else(|e| panic!("{e}")),
            })
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        let clock: Arc<dyn Clock> = Arc::new(TokioClock(tokio::time::Instant::now()));
        let get = GetPowerSchedule::new(store.clone(), Arc::new(Utc), clock.clone());
        let request = RequestPowerAction::new(power.clone(), PowerActionGate::default());
        let cancel = CancellationToken::new();
        let task = spawn(get, request, clock, grace, cancel.clone());
        Setup {
            power,
            store,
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
    async fn stops_when_cancelled() {
        let s = setup(Duration::ZERO).await;
        tokio::time::sleep(Duration::from_secs(5)).await;
        stop(s).await;
    }
}
