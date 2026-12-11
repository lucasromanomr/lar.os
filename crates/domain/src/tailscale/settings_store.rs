//! Port: what LarOS remembers about the owner's Tailscale setup.

use async_trait::async_trait;

use super::UpOptions;
use crate::DomainError;

/// The options of the last successful `up`, and the auth key when the owner
/// chose to keep it (`tailscale_settings`, one row). Kept so Tailscale can be
/// turned off and back on with one tap, without pasting the key again.
#[async_trait]
pub trait TailscaleSettingsStore: Send + Sync {
    /// `None` until the first save.
    async fn load(&self) -> Result<Option<UpOptions>, DomainError>;
    /// Replaces what is kept, key included (`None` forgets it).
    async fn save(&self, options: &UpOptions) -> Result<(), DomainError>;
}
