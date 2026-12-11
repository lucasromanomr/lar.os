use std::time::SystemTime;

use async_trait::async_trait;

use super::{BackupPlan, NewPlan, PlanId, PlanSettings, RestoreTest};
use crate::DomainError;

/// Port: the saved plans.
#[async_trait]
pub trait PlanStore: Send + Sync {
    /// All plans, oldest first.
    async fn list(&self) -> Result<Vec<BackupPlan>, DomainError>;
    async fn get(&self, id: PlanId) -> Result<Option<BackupPlan>, DomainError>;
    async fn insert(&self, plan: &NewPlan, at: SystemTime) -> Result<BackupPlan, DomainError>;
    /// Saves new settings, and `schedule_since` as the moment the schedule
    /// was last set. `NotFound` when the plan does not exist.
    async fn update(
        &self,
        id: PlanId,
        settings: &PlanSettings,
        schedule_since: SystemTime,
    ) -> Result<(), DomainError>;
    /// Keeps `test` as the plan's newest restore test.
    async fn record_test(&self, id: PlanId, test: &RestoreTest) -> Result<(), DomainError>;
    /// Deletes the plan and its runs; `false` when there was none.
    async fn delete(&self, id: PlanId) -> Result<bool, DomainError>;
}
