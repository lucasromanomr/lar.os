//! Port: where the tunnel token and its metadata are kept.

use async_trait::async_trait;

use super::{CloudflareDisplayName, TunnelToken};
use crate::DomainError;

/// The token and locally saved details from the same database row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedTunnel {
    /// Token used by the connector.
    pub token: TunnelToken,
    /// Account name learned by Connect, absent for manually entered tokens.
    pub account_name: Option<CloudflareDisplayName>,
    /// Whether LarOS created this tunnel.
    pub created_by_laros: bool,
}

/// The saved tunnel (one per server).
#[async_trait]
pub trait TunnelStore: Send + Sync {
    /// Reads the token and metadata together so a replacement cannot mix them.
    async fn load_saved(&self) -> Result<Option<SavedTunnel>, DomainError>;

    /// Reads only the saved token.
    async fn load(&self) -> Result<Option<TunnelToken>, DomainError> {
        Ok(self.load_saved().await?.map(|saved| saved.token))
    }

    /// Saves a manually supplied token without an account name.
    async fn save(&self, token: &TunnelToken) -> Result<(), DomainError> {
        self.save_connection(token, None, false).await
    }

    /// Saves a token and records that LarOS created its tunnel.
    async fn save_created(&self, token: &TunnelToken) -> Result<(), DomainError> {
        self.save_connection(token, None, true).await
    }

    /// Saves a token and account name atomically, keeping the owner flag for the same tunnel.
    async fn save_connection(
        &self,
        token: &TunnelToken,
        account_name: Option<&CloudflareDisplayName>,
        created: bool,
    ) -> Result<(), DomainError>;

    /// Whether the currently saved tunnel was created by LarOS.
    async fn created_by_laros(&self) -> Result<bool, DomainError> {
        Ok(self
            .load_saved()
            .await?
            .is_some_and(|saved| saved.created_by_laros))
    }

    /// Forgets the token and its metadata. An empty store is fine.
    async fn clear(&self) -> Result<(), DomainError>;
}
