use lar_domain::DomainError;
use lar_domain::power::PowerReading;

use super::EnergyLedger;

/// Use case: the newest power reading taken by the sampler.
#[derive(Debug, Clone)]
pub struct GetPowerNow {
    ledger: EnergyLedger,
}

impl GetPowerNow {
    pub fn new(ledger: EnergyLedger) -> Self {
        Self { ledger }
    }

    /// `Unavailable` until the sampler has taken its first reading.
    pub async fn execute(&self) -> Result<PowerReading, DomainError> {
        self.ledger
            .lock()
            .await
            .latest
            .ok_or(DomainError::Unavailable("a power reading"))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::RecordEnergySample;
    use super::super::fakes::{FakeMeter, MemoryEnergy, MemoryEnergySettings, SteppingClock};
    use super::*;

    #[tokio::test]
    async fn unavailable_until_the_first_sample() {
        let ledger = EnergyLedger::default();
        let now = GetPowerNow::new(ledger.clone());
        assert!(matches!(now.execute().await, Err(DomainError::Unavailable(_))));
        RecordEnergySample::new(
            Arc::new(FakeMeter::watts(6.5)),
            Arc::new(MemoryEnergySettings::default()),
            Arc::new(MemoryEnergy::default()),
            Arc::new(SteppingClock::at(1_000)),
            ledger,
        )
        .execute()
        .await
        .unwrap();
        let reading = now.execute().await.unwrap();
        assert!((reading.watts - 6.5).abs() < 1e-9);
    }
}
