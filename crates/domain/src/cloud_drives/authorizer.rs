use std::time::Duration;

use async_trait::async_trait;

use super::{AuthCallback, CloudProvider, OAuthClient, OAuthToken};
use crate::DomainError;

/// What the user needs to sign in: the provider's page to open, and how long
/// the sign-in stays open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorizationPrompt {
    /// The provider's sign-in page (`https://accounts.google.com/...`).
    pub auth_url: String,
    /// The `state` value the answer must carry.
    pub state: String,
    /// The sign-in is abandoned after this long.
    pub expires_in: Duration,
}

/// A sign-in in progress (an `rclone authorize` process waiting for the
/// answer). Dropping it cancels the sign-in and stops the process.
#[async_trait]
pub trait PendingAuthorization: Send + Sync + std::fmt::Debug {
    /// What to show the user.
    fn prompt(&self) -> &AuthorizationPrompt;

    /// Hands the provider's answer to the waiting process and returns the
    /// token it obtained. `Invalid` when the provider refuses the code or the
    /// sign-in expired.
    async fn complete(self: Box<Self>, callback: &AuthCallback) -> Result<OAuthToken, DomainError>;
}

/// Port: starts sign-ins with an online storage provider.
#[async_trait]
pub trait Authorizer: Send + Sync {
    /// Starts a sign-in, with the user's own OAuth client when given. Only
    /// one runs at a time (rclone listens on a fixed local port); the caller
    /// drops the previous one first. `Unavailable` when `rclone` is missing.
    async fn begin(
        &self,
        provider: CloudProvider,
        client: Option<&OAuthClient>,
    ) -> Result<Box<dyn PendingAuthorization>, DomainError>;
}
