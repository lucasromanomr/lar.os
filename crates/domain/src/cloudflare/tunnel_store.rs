//! Port: where the tunnel token is kept.

use async_trait::async_trait;

use super::TunnelToken;
use crate::DomainError;

/// The saved tunnel token (one tunnel per server).
#[async_trait]
pub trait TunnelStore: Send + Sync {
    async fn load(&self) -> Result<Option<TunnelToken>, DomainError>;
    async fn save(&self, token: &TunnelToken) -> Result<(), DomainError>;
    /// Forgets the token; nothing saved is fine.
    async fn clear(&self) -> Result<(), DomainError>;
}
