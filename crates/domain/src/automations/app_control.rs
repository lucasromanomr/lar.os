use async_trait::async_trait;

use crate::DomainError;
use crate::apps::{AppId, AppStatus, ContainerAction};

/// Port: what automations need from the apps feature.
#[async_trait]
pub trait AppControl: Send + Sync {
    /// Status of every installed app (`Unknown` while Docker does not answer).
    async fn statuses(&self) -> Result<Vec<(AppId, AppStatus)>, DomainError>;
    /// Starts, stops or restarts an installed app.
    async fn control(&self, app: &AppId, action: ContainerAction) -> Result<(), DomainError>;
}
