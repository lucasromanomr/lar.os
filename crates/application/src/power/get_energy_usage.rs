use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::power::{
    EnergyRange, EnergySettings, EnergySettingsStore, EnergyStore, HOUR_SECONDS, LocalOffset, PowerMeter,
    PowerSource, sum_into,
};
use time::{OffsetDateTime, UtcOffset};

use super::EnergyLedger;

/// One point of an energy chart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnergyPoint {
    /// Start of the point's window, Unix seconds.
    pub start: i64,
    pub kwh: f64,
}

/// Energy over a range, priced with the current settings.
#[derive(Debug, Clone, PartialEq)]
pub struct EnergyUsage {
    pub range: EnergyRange,
    pub points: Vec<EnergyPoint>,
    pub total_kwh: f64,
    pub cost: f64,
    pub settings: EnergySettings,
    pub source: PowerSource,
    /// Offset the days and months were cut at, so clients label them in the same calendar.
    pub utc_offset: UtcOffset,
}

/// Use case: energy used per hour, day or month, with its cost.
#[derive(Clone)]
pub struct GetEnergyUsage {
    store: Arc<dyn EnergyStore>,
    settings: Arc<dyn EnergySettingsStore>,
    offset: Arc<dyn LocalOffset>,
    meter: Arc<dyn PowerMeter>,
    clock: Arc<dyn Clock>,
    ledger: EnergyLedger,
}

impl std::fmt::Debug for GetEnergyUsage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetEnergyUsage").finish_non_exhaustive()
    }
}

impl GetEnergyUsage {
    pub fn new(
        store: Arc<dyn EnergyStore>,
        settings: Arc<dyn EnergySettingsStore>,
        offset: Arc<dyn LocalOffset>,
        meter: Arc<dyn PowerMeter>,
        clock: Arc<dyn Clock>,
        ledger: EnergyLedger,
    ) -> Self {
        Self {
            store,
            settings,
            offset,
            meter,
            clock,
            ledger,
        }
    }

    pub async fn execute(&self, range: EnergyRange) -> Result<EnergyUsage, DomainError> {
        let settings = self.settings.load().await?;
        let offset = self.offset.offset().await.unwrap_or_else(|e| {
            tracing::warn!(error = %e, "could not read the local UTC offset, using UTC");
            UtcOffset::UTC
        });
        let spans = range.spans(OffsetDateTime::from(self.clock.now()), offset);
        let (from, to) = match (spans.first(), spans.last()) {
            (Some(first), Some(last)) => (first.start, last.end),
            _ => return Err(DomainError::external("energy", "empty range")),
        };
        let mut hours = {
            // Stored rows and the in-memory hours are read under the ledger lock,
            // so an hour being written right now is counted exactly once.
            let state = self.ledger.lock().await;
            // From one hour earlier: the hour that crosses into the first span counts in part.
            let mut hours = self.store.hours_between(from - HOUR_SECONDS, to).await?;
            hours.extend(state.acc.unflushed());
            hours
        };
        hours.sort_by_key(|h| h.hour_start);
        let wh = sum_into(&spans, &hours);
        let points: Vec<EnergyPoint> = spans
            .iter()
            .zip(&wh)
            .map(|(s, wh)| EnergyPoint {
                start: s.start,
                kwh: wh / 1000.0,
            })
            .collect();
        let total_kwh = wh.iter().sum::<f64>() / 1000.0;
        Ok(EnergyUsage {
            range,
            cost: settings.cost_of(total_kwh),
            points,
            total_kwh,
            settings,
            source: self.meter.source(),
            utc_offset: offset,
        })
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::power::HourEnergy;

    use super::super::fakes::{FakeMeter, FixedOffset, MemoryEnergy, MemoryEnergySettings, SteppingClock};
    use super::super::record_energy_sample::RecordEnergySample;
    use super::*;

    const H: i64 = 1_796_904_000; // 2026-12-10T12:00:00Z

    #[tokio::test]
    async fn day_counts_stored_and_in_memory_hours() {
        let store = Arc::new(MemoryEnergy::default());
        store
            .add_hours(&[
                HourEnergy {
                    hour_start: H - 3600,
                    wh: 500.0,
                },
                HourEnergy {
                    hour_start: H - 25 * 3600,
                    wh: 9_999.0,
                }, // outside the day
            ])
            .await
            .unwrap();
        let clock = Arc::new(SteppingClock::at(u64::try_from(H).unwrap()));
        let ledger = EnergyLedger::default();
        let settings = Arc::new(MemoryEnergySettings::default());
        let meter = Arc::new(FakeMeter::watts(3600.0));
        let record = RecordEnergySample::new(
            meter.clone(),
            settings.clone(),
            store.clone(),
            clock.clone(),
            ledger.clone(),
        );
        record.execute().await.unwrap();
        clock.advance(25);
        record.execute().await.unwrap(); // 25 Wh in the current hour, in memory only
        let usage = GetEnergyUsage::new(
            store,
            settings,
            Arc::new(FixedOffset::hours(0)),
            meter,
            clock,
            ledger,
        )
        .execute(EnergyRange::Day)
        .await
        .unwrap();
        assert_eq!(usage.points.len(), 24);
        assert_eq!(usage.points[23].start, H);
        assert!((usage.points[23].kwh - 0.025).abs() < 1e-9);
        assert!((usage.points[22].kwh - 0.5).abs() < 1e-9);
        assert!((usage.total_kwh - 0.525).abs() < 1e-9);
        assert!((usage.cost - 0.42).abs() < 1e-9, "0.525 kWh at 0.80");
        assert_eq!(usage.settings.currency().as_str(), "BRL");
        assert_eq!(usage.utc_offset, UtcOffset::UTC);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn queries_racing_the_hourly_write_never_double_count() {
        let store = Arc::new(MemoryEnergy::default().slow_writes());
        let clock = Arc::new(SteppingClock::at(u64::try_from(H).unwrap()));
        let ledger = EnergyLedger::default();
        let settings = Arc::new(MemoryEnergySettings::default());
        let meter = Arc::new(FakeMeter::watts(3600.0));
        let record = RecordEnergySample::new(
            meter.clone(),
            settings.clone(),
            store.clone(),
            clock.clone(),
            ledger.clone(),
        );
        let usage = GetEnergyUsage::new(
            store,
            settings,
            Arc::new(FixedOffset::hours(0)),
            meter,
            clock.clone(),
            ledger,
        );
        record.execute().await.unwrap();
        for step in 1..=20 {
            // 1200 s per step: every third sample closes an hour and runs the (slow) write.
            clock.advance(1200);
            let sampler = {
                let record = record.clone();
                tokio::spawn(async move { record.execute().await.unwrap() })
            };
            let readers: Vec<_> = (0..4)
                .map(|_| {
                    let usage = usage.clone();
                    tokio::spawn(async move { usage.execute(EnergyRange::Week).await.unwrap() })
                })
                .collect();
            sampler.await.unwrap();
            // Each sample books 30 Wh (the 1200 s gap is cut to 30 s at 3600 W).
            let after = f64::from(step) * 30.0;
            for r in readers {
                let total = r.await.unwrap().total_kwh * 1000.0;
                // A reader sees the state before or after the sample, never a mix.
                assert!(
                    (total - after).abs() < 1e-6 || (total - (after - 30.0)).abs() < 1e-6,
                    "step {step}: total {total}, expected {after} or {}",
                    after - 30.0
                );
            }
        }
    }
}
