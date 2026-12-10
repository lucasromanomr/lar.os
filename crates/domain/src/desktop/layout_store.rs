use async_trait::async_trait;

use super::DesktopLayout;
use crate::DomainError;

/// Port: the saved desktop layout.
#[async_trait]
pub trait DesktopLayoutStore: Send + Sync {
    /// The saved layout; empty when nothing was saved yet.
    async fn load(&self) -> Result<DesktopLayout, DomainError>;
    /// Replaces the whole layout.
    async fn save(&self, layout: &DesktopLayout) -> Result<(), DomainError>;
}
