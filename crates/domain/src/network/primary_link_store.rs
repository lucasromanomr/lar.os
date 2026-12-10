use async_trait::async_trait;

use super::PrimaryLink;
use crate::DomainError;

/// Port: where the confirmed primary-link choice is kept across restarts.
#[async_trait]
pub trait PrimaryLinkStore: Send + Sync {
    /// The saved choice; `Automatic` when none was ever saved.
    async fn load(&self) -> Result<PrimaryLink, DomainError>;
    async fn save(&self, link: &PrimaryLink) -> Result<(), DomainError>;
}
