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
}
