use async_trait::async_trait;

use super::{MeterValue, PowerSource};
use crate::DomainError;

/// Port: whatever tells how much power the machine draws.
#[async_trait]
pub trait PowerMeter: Send + Sync {
    /// Which kind of meter this is; fixed for the meter's life.
    fn source(&self) -> PowerSource;
    /// One reading. Meters that work on deltas compare with their previous reading.
    async fn read(&self) -> Result<MeterValue, DomainError>;
}
