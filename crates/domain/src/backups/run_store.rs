use std::time::SystemTime;

use async_trait::async_trait;

use super::{BackupRun, PlanId};
use crate::DomainError;
use crate::apps::AppId;

/// Port: the runs of every plan.
#[async_trait]
pub trait RunStore: Send + Sync {
    /// Records a new running run with no items yet.
    async fn start(&self, plan: PlanId, at: SystemTime) -> Result<BackupRun, DomainError>;
    /// Saves the run's state and items.
    async fn save(&self, run: &BackupRun) -> Result<(), DomainError>;
    /// The plan's last `limit` runs, newest first.
    async fn list(&self, plan: PlanId, limit: u32) -> Result<Vec<BackupRun>, DomainError>;
    /// Marks runs still `Running` from before a restart as `Interrupted`.
    async fn interrupt_unfinished(&self, at: SystemTime) -> Result<(), DomainError>;
    /// Remembers that a copy is about to stop `app`, so a restart in the middle can start it again.
    async fn remember_stopped(&self, app: &AppId) -> Result<(), DomainError>;
    /// Forgets `app`: it runs again.
    async fn forget_stopped(&self, app: &AppId) -> Result<(), DomainError>;
    /// Apps a copy stopped and nothing started again.
    async fn stopped_apps(&self) -> Result<Vec<AppId>, DomainError>;
}
