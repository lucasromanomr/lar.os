use async_trait::async_trait;

use super::{Share, ShareId, ShareSpec, TimeMachine};
use crate::DomainError;

/// Port: where shares and the Time Machine destination are kept.
#[async_trait]
pub trait ShareStore: Send + Sync {
    /// Every share, sorted by name without case.
    async fn list(&self) -> Result<Vec<Share>, DomainError>;
    /// Saves a new share. A name already taken (without case) is `Conflict`.
    async fn insert(&self, spec: &ShareSpec) -> Result<Share, DomainError>;
    /// Replaces a share. Unknown id is `NotFound`; a name taken is `Conflict`.
    async fn update(&self, share: &Share) -> Result<(), DomainError>;
    /// Removes a share. Unknown id is `NotFound`.
    async fn delete(&self, id: ShareId) -> Result<(), DomainError>;
    /// The destination; [`TimeMachine::default`] until first saved.
    async fn time_machine(&self) -> Result<TimeMachine, DomainError>;
    async fn save_time_machine(&self, time_machine: &TimeMachine) -> Result<(), DomainError>;
}
