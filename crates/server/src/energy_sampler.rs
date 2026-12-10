//! Background power sampling: one reading every few seconds until shutdown,
//! then the partial hour is written so no measured energy is lost.

use std::time::Duration;

use lar_application::power::RecordEnergySample;
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;

/// Ten seconds: cheap to read, fine enough for an hourly chart.
pub const EVERY: Duration = Duration::from_secs(10);

/// Longest wait for the final write on shutdown.
const FLUSH_LIMIT: Duration = Duration::from_secs(3);

/// Samples now and then every `every`. When `cancel` fires, finishes the
/// sample in progress, stops and flushes the open hour.
pub fn spawn(record: RecordEnergySample, every: Duration, cancel: CancellationToken) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(every);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut failing = false;
        loop {
            tokio::select! {
                () = cancel.cancelled() => break,
                _ = ticks.tick() => {}
            }
            // Not raced against `cancel`: a sample is short (every meter has a time limit),
            // and dropping one halfway through its database write could book an hour twice.
            let outcome = record.execute().await;
            // Log a failing meter once, not every ten seconds.
            match outcome {
                Ok(_) if failing => {
                    tracing::info!("power readings are back");
                    failing = false;
                }
                Ok(_) => {}
                Err(e) if !failing => {
                    tracing::warn!(error = %e, "power reading failed");
                    failing = true;
                }
                Err(_) => {}
            }
        }
        match tokio::time::timeout(FLUSH_LIMIT, record.flush()).await {
            Ok(Ok(())) => tracing::debug!("energy sampler stopped"),
            Ok(Err(e)) => tracing::warn!(error = %e, "could not store the last partial hour of energy"),
            Err(_) => tracing::warn!("storing the last partial hour of energy timed out"),
        }
    })
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::SystemTime;

    use async_trait::async_trait;
    use lar_application::power::EnergyLedger;
    use lar_domain::DomainError;
    use lar_domain::auth::Clock;
    use lar_domain::power::{
        EnergySettings, EnergySettingsStore, EnergyStore, HourEnergy, MeterValue, PowerMeter, PowerSource,
    };

    use super::*;

    struct Meter;

    #[async_trait]
    impl PowerMeter for Meter {
        fn source(&self) -> PowerSource {
            PowerSource::Rapl
        }
        async fn read(&self) -> Result<MeterValue, DomainError> {
            Ok(MeterValue::Watts(3600.0))
        }
    }

    #[derive(Default)]
    struct Store(Mutex<Vec<HourEnergy>>);

    #[async_trait]
    impl EnergyStore for Store {
        async fn add_hours(&self, hours: &[HourEnergy]) -> Result<(), DomainError> {
            self.0
                .lock()
                .map_err(|e| DomainError::external("lock", e))?
                .extend_from_slice(hours);
            Ok(())
        }
        async fn hours_between(&self, _: i64, _: i64) -> Result<Vec<HourEnergy>, DomainError> {
            Ok(vec![])
        }
        async fn prune_before(&self, _: i64) -> Result<u64, DomainError> {
            Ok(0)
        }
    }

    struct Defaults;

    #[async_trait]
    impl EnergySettingsStore for Defaults {
        async fn load(&self) -> Result<EnergySettings, DomainError> {
            Ok(EnergySettings::default())
        }
        async fn save(&self, _: &EnergySettings) -> Result<(), DomainError> {
            Ok(())
        }
    }

    /// Wall time that follows tokio's (paused) clock.
    struct TokioClock(tokio::time::Instant);

    impl Clock for TokioClock {
        fn now(&self) -> SystemTime {
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_904_000) + self.0.elapsed()
        }
    }

    #[tokio::test(start_paused = true)]
    async fn samples_until_cancelled_then_stores_the_partial_hour() {
        let store = Arc::new(Store::default());
        let record = RecordEnergySample::new(
            Arc::new(Meter),
            Arc::new(Defaults),
            store.clone(),
            Arc::new(TokioClock(tokio::time::Instant::now())),
            EnergyLedger::default(),
        );
        let cancel = CancellationToken::new();
        let task = spawn(record, EVERY, cancel.clone());
        // Samples at 0, 10, ..., 60 s: six 10 s gaps at 3600 W = 60 Wh.
        tokio::time::sleep(Duration::from_secs(65)).await;
        assert!(
            store.0.lock().unwrap_or_else(|e| e.into_inner()).is_empty(),
            "nothing finished yet"
        );
        cancel.cancel();
        task.await.unwrap_or_else(|e| panic!("{e}"));
        let stored = store.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
        assert_eq!(stored.len(), 1);
        assert!((stored[0].wh - 60.0).abs() < 1e-6, "{}", stored[0].wh);
    }
}
