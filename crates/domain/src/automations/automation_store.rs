use async_trait::async_trait;

use crate::DomainError;

use super::{Automation, AutomationPatch, NewAutomation, Outcome};

/// Port: where automations are kept.
#[async_trait]
pub trait AutomationStore: Send + Sync {
    async fn list(&self) -> Result<Vec<Automation>, DomainError>;
    async fn get(&self, id: i64) -> Result<Automation, DomainError>;
    async fn add(&self, new: &NewAutomation) -> Result<Automation, DomainError>;
    async fn update(&self, id: i64, patch: &AutomationPatch) -> Result<Automation, DomainError>;
    async fn remove(&self, id: i64) -> Result<(), DomainError>;
    /// Records how the last run went.
    async fn record(&self, id: i64, outcome: &Outcome) -> Result<(), DomainError>;
}
