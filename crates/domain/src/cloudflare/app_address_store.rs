//! Persistence for the one enabled app-address zone, including remote ownership.

use async_trait::async_trait;

use super::AppAddressScope;
use crate::DomainError;

/// Saved ownership and naming information for the wildcard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppAddressSettings {
    /// The selected publication's name and DNS zone.
    pub scope: AppAddressScope,
    /// The Cloudflare zone that owns the wildcard record.
    pub zone_id: String,
    /// The tunnel whose ingress LarOS may remove, even if the connector changes later.
    pub tunnel_id: String,
    /// The original ingress service, used to recognize the rule if the port changes.
    pub origin: String,
    /// Wildcard CNAME id, present only if LarOS created the record.
    pub dns_record_id: Option<String>,
    /// Whether LarOS inserted the wildcard ingress rule.
    pub created_ingress: bool,
}

/// Store for the app-address setting, independent of the saved tunnel token.
#[async_trait]
pub trait AppAddressStore: Send + Sync {
    /// Reads the setting. No row means the feature is off.
    async fn load(&self) -> Result<Option<AppAddressSettings>, DomainError>;
    /// Saves the selected name and both remote ownership markers together.
    async fn save(&self, settings: &AppAddressSettings) -> Result<(), DomainError>;
    /// Turns off local resolution, even when the tunnel credentials are gone.
    async fn clear(&self) -> Result<(), DomainError>;
}
