use async_trait::async_trait;

use super::{Channel, ChannelPatch, NewChannel};
use crate::DomainError;

/// Port: the saved channels, with their secrets.
#[async_trait]
pub trait ChannelStore: Send + Sync {
    /// Every channel, oldest first.
    async fn list(&self) -> Result<Vec<Channel>, DomainError>;
    /// One channel. `NotFound` when there is none with that id.
    async fn get(&self, id: i64) -> Result<Channel, DomainError>;
    /// Saves a new, enabled channel.
    async fn add(&self, channel: &NewChannel) -> Result<Channel, DomainError>;
    /// Changes the fields set in `patch`. `NotFound` when there is none with that id.
    async fn update(&self, id: i64, patch: &ChannelPatch) -> Result<Channel, DomainError>;
    /// Forgets a channel. `NotFound` when there is none with that id.
    async fn remove(&self, id: i64) -> Result<(), DomainError>;
}
