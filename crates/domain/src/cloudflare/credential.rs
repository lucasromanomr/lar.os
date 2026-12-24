//! The shared Cloudflare API credential for tunnels and DNS challenges.

use async_trait::async_trait;

use crate::DomainError;
use crate::certificates::ApiToken;

/// Supplies a valid Cloudflare API token now, if configured.
///
/// A source may refresh or rotate its token. Ask again for each operation and
/// do not cache the result.
#[async_trait]
pub trait CloudflareCredential: Send + Sync {
    /// Reads the current credential without returning it to the client.
    async fn token(&self) -> Result<Option<ApiToken>, DomainError>;
    /// Reports the saved source without asking Cloudflare for a new token.
    async fn status(&self) -> Result<CredentialStatus, DomainError>;
    /// Saves a verified API key in place of any grant.
    async fn replace_key(&self, key: &ApiToken) -> Result<(), DomainError>;
    /// Forgets a key or grant alike, and asks Cloudflare to revoke a grant.
    async fn forget(&self) -> Result<(), DomainError>;
}

/// Displayable source of the Cloudflare API credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialKind {
    /// No saved credential.
    None,
    /// A pasted key.
    ApiKey,
    /// An OAuth grant, including one that needs reconnection.
    OAuth,
}

/// Read-only credential status, available without refreshing a bearer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CredentialStatus {
    /// Source of the saved credential.
    pub kind: CredentialKind,
    /// A saved grant needs a new sign-in.
    pub reconnect_needed: bool,
}

/// Saved Cloudflare credentials. A grant takes precedence over a key.
#[derive(Debug)]
pub enum SavedCredential {
    /// Neither source is configured.
    None,
    /// The pasted key.
    ApiKey(ApiToken),
    /// The current grant.
    OAuth(super::OAuthGrant),
    /// An OAuth row is present, but its contents cannot be used.
    UnreadableOAuth,
}

impl SavedCredential {
    /// Reduces the saved value to fields safe to send to the UI.
    pub fn status(&self) -> CredentialStatus {
        let (kind, reconnect_needed) = match self {
            Self::None => (CredentialKind::None, false),
            Self::ApiKey(_) => (CredentialKind::ApiKey, false),
            Self::OAuth(grant) => (CredentialKind::OAuth, grant.reconnect_needed),
            Self::UnreadableOAuth => (CredentialKind::OAuth, true),
        };
        CredentialStatus {
            kind,
            reconnect_needed,
        }
    }
}

/// Storage for the single Cloudflare credential.
#[async_trait]
pub trait CloudflareCredentialStore: Send + Sync {
    /// Reads the grant first, falling back to a pasted key if there is no grant.
    /// An unreadable grant row is distinct from a database failure.
    async fn load(&self) -> Result<SavedCredential, DomainError>;
    /// Atomically keeps the grant and forgets the pasted key.
    async fn save_grant(&self, grant: &super::OAuthGrant) -> Result<(), DomainError>;
    /// Atomically keeps the key and forgets the grant.
    async fn save_key(&self, key: &ApiToken) -> Result<(), DomainError>;
    /// Forgets only the grant.
    async fn clear_grant(&self) -> Result<(), DomainError>;
    /// Atomically forgets the grant and the key.
    async fn clear(&self) -> Result<(), DomainError>;
}
