use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::power::{
    EnergySettingsStore, EnergyStore, MeterValue, PowerMeter, PowerReading, estimate_watts, sample_energy_wh,
};

use super::EnergyLedger;
use super::energy_ledger::LedgerState;

/// How long hourly totals are kept.
const RETENTION: Duration = Duration::from_secs(400 * 86_400);

/// Use case: take one power sample, add its energy to the current hour and
/// write finished hours to the store. Run by the sampler task every few seconds.
#[derive(Clone)]
pub struct RecordEnergySample {
    meter: Arc<dyn PowerMeter>,
    settings: Arc<dyn EnergySettingsStore>,
    store: Arc<dyn EnergyStore>,
    clock: Arc<dyn Clock>,
    ledger: EnergyLedger,
}

impl std::fmt::Debug for RecordEnergySample {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordEnergySample").finish_non_exhaustive()
    }
}

impl RecordEnergySample {
    pub fn new(
        meter: Arc<dyn PowerMeter>,
        settings: Arc<dyn EnergySettingsStore>,
        store: Arc<dyn EnergyStore>,
        clock: Arc<dyn Clock>,
        ledger: EnergyLedger,
    ) -> Self {
        Self {
            meter,
            settings,
            store,
            clock,
            ledger,
        }
    }

    /// Reads the meter once and books the energy since the previous sample.
    pub async fn execute(&self) -> Result<PowerReading, DomainError> {
        // The meter and the settings are read before taking the lock: readers never wait on them.
        let watts = match self.meter.read().await? {
            MeterValue::Watts(w) => w,
            MeterValue::CpuBusy(busy) => {
                let s = self.settings.load().await?;
                estimate_watts(s.estimate_idle_watts(), s.estimate_max_watts(), busy)
            }
        };
        let now = self.clock.now();
        let reading = PowerReading {
            watts,
            source: self.meter.source(),
            at: now,
        };
        let mut state = self.ledger.lock().await;
        let elapsed = state
            .last_sample
            .and_then(|prev| now.duration_since(prev).ok())
            .map_or(0.0, |d| d.as_secs_f64());
        state.last_sample = Some(now);
        state.latest = Some(reading);
        state.acc.add(unix(now), sample_energy_wh(watts, elapsed));
        if !state.acc.finished().is_empty() {
            self.write_finished(&mut state, now).await;
        }
        Ok(reading)
    }

    /// Closes the open hour and writes everything pending. Called on shutdown.
    pub async fn flush(&self) -> Result<(), DomainError> {
        let mut state = self.ledger.lock().await;
        state.acc.close_open_hour();
        let hours = state.acc.finished().to_vec();
        if hours.is_empty() {
            return Ok(());
        }
        self.store.add_hours(&hours).await?;
        state.acc.clear_finished();
        Ok(())
    }

    /// Writes the finished hours while the ledger is locked. A failed write
    /// keeps them in memory for the next try.
    async fn write_finished(&self, state: &mut LedgerState, now: SystemTime) {
        let hours = state.acc.finished().to_vec();
        if let Err(e) = self.store.add_hours(&hours).await {
            tracing::warn!(error = %e, hours = hours.len(), "could not store hourly energy, will retry");
            return;
        }
        state.acc.clear_finished();
        let cutoff = unix(now) - i64::try_from(RETENTION.as_secs()).unwrap_or(i64::MAX);
        if let Err(e) = self.store.prune_before(cutoff).await {
            tracing::warn!(error = %e, "could not prune old energy data");
        }
    }
}

/// Unix seconds; times before 1970 count as negative.
pub(super) fn unix(t: SystemTime) -> i64 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_secs()).unwrap_or(i64::MAX),
        Err(e) => -i64::try_from(e.duration().as_secs()).unwrap_or(i64::MAX),
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::power::{EnergySettings, HourEnergy, PowerSource};

    use super::super::fakes::{FakeMeter, MemoryEnergy, MemoryEnergySettings, SteppingClock};
    use super::*;

    const H: u64 = 1_796_904_000; // 2026-12-10T12:00:00Z, a whole hour

    struct Setup {
        record: RecordEnergySample,
        clock: Arc<SteppingClock>,
        store: Arc<MemoryEnergy>,
        ledger: EnergyLedger,
    }

    fn setup(meter: FakeMeter) -> Setup {
        let clock = Arc::new(SteppingClock::at(H));
        let store = Arc::new(MemoryEnergy::default());
        let ledger = EnergyLedger::default();
        let record = RecordEnergySample::new(
            Arc::new(meter),
            Arc::new(MemoryEnergySettings::default()),
            store.clone(),
            clock.clone(),
            ledger.clone(),
        );
        Setup {
            record,
            clock,
            store,
            ledger,
        }
    }

    #[tokio::test]
    async fn integrates_watts_over_time_and_writes_finished_hours() {
        let s = setup(FakeMeter::watts(36.0));
        s.record.execute().await.unwrap(); // first sample: no elapsed time yet
        for _ in 0..360 {
            s.clock.advance(10);
            s.record.execute().await.unwrap();
        }
        // 3600 s at 36 W = 36 Wh; the last sample is at H + 3600, the next hour.
        let stored = s.store.all();
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].hour_start, i64::try_from(H).unwrap());
        assert!((stored[0].wh - 35.9).abs() < 1e-9, "{}", stored[0].wh);
        let pending = s.ledger.lock().await.acc.unflushed();
        assert!(
            (pending[0].wh - 0.1).abs() < 1e-9,
            "last 10 s booked in the new hour"
        );
    }

    #[tokio::test]
    async fn estimate_uses_the_saved_watts() {
        let s = setup(FakeMeter::busy(0.5));
        let reading = s.record.execute().await.unwrap();
        let d = EnergySettings::default();
        let expected = d.estimate_idle_watts() + (d.estimate_max_watts() - d.estimate_idle_watts()) / 2.0;
        assert!((reading.watts - expected).abs() < 1e-9);
        assert_eq!(reading.source, PowerSource::Estimate);
    }

    #[tokio::test]
    async fn a_failed_write_keeps_the_hour_for_later() {
        let s = setup(FakeMeter::watts(3600.0));
        s.record.execute().await.unwrap();
        s.clock.advance(10);
        s.record.execute().await.unwrap();
        s.store.fail_writes(true);
        s.clock.advance(3600);
        s.record.execute().await.unwrap();
        assert!(s.store.all().is_empty());
        assert_eq!(s.ledger.lock().await.acc.finished().len(), 1);
        s.store.fail_writes(false);
        s.clock.advance(3600);
        s.record.execute().await.unwrap();
        let hours: Vec<i64> = s.store.all().iter().map(|h| h.hour_start).collect();
        let h = i64::try_from(H).unwrap();
        assert_eq!(hours, [h, h + 3600]);
    }

    #[tokio::test]
    async fn flush_writes_the_partial_hour_and_prunes_old_data() {
        let s = setup(FakeMeter::watts(3600.0));
        let old = i64::try_from(H).unwrap() - 401 * 86_400;
        s.store
            .add_hours(&[HourEnergy {
                hour_start: old,
                wh: 1.0,
            }])
            .await
            .unwrap();
        s.record.execute().await.unwrap();
        s.clock.advance(10);
        s.record.execute().await.unwrap();
        s.record.flush().await.unwrap();
        let stored = s.store.all();
        assert_eq!(stored.len(), 2, "flush does not prune");
        assert!((stored[1].wh - 10.0).abs() < 1e-9);
        assert!(s.ledger.lock().await.acc.unflushed().is_empty());
        // The next finished hour prunes what is older than 400 days.
        s.clock.advance(3600);
        s.record.execute().await.unwrap();
        s.clock.advance(3600);
        s.record.execute().await.unwrap();
        assert!(s.store.all().iter().all(|h| h.hour_start != old));
    }

    #[tokio::test]
    async fn a_meter_failure_books_nothing() {
        let s = setup(FakeMeter::failing());
        assert!(s.record.execute().await.is_err());
        assert!(s.ledger.lock().await.latest.is_none());
    }
}
