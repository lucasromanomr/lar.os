use async_trait::async_trait;

use super::PowerSchedule;
use crate::DomainError;

/// Port: where the single power schedule is kept.
#[async_trait]
pub trait PowerScheduleStore: Send + Sync {
    /// The saved schedule, or the disabled default when none was saved.
    async fn load(&self) -> Result<PowerSchedule, DomainError>;
    /// Replaces the saved schedule.
    async fn save(&self, schedule: &PowerSchedule) -> Result<(), DomainError>;
}
