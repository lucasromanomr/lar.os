//! Starts a browser-session-bound Cloudflare OAuth attempt.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::SessionToken;
use lar_domain::cloudflare::CloudflareOAuth;

use super::OAuthPending;

/// Starts a new Cloudflare authorization request.
#[derive(Clone)]
pub struct StartCloudflareOAuth {
    oauth: Arc<dyn CloudflareOAuth>,
    pending: OAuthPending,
}

impl std::fmt::Debug for StartCloudflareOAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StartCloudflareOAuth").finish_non_exhaustive()
    }
}

impl StartCloudflareOAuth {
    /// Shares pending attempts with the finish use case.
    pub fn new(oauth: Arc<dyn CloudflareOAuth>, pending: OAuthPending) -> Self {
        Self { oauth, pending }
    }

    /// Whether the build can start OAuth sign-in.
    pub fn available(&self) -> bool {
        self.oauth.available()
    }

    /// Builds an authorization URL for the origin already checked at the HTTP boundary.
    pub fn execute(&self, session: &SessionToken, return_to: &str) -> Result<String, DomainError> {
        self.pending.start(self.oauth.as_ref(), session, return_to)
    }
}
