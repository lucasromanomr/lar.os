//! Exchanges a callback once and connects the server with the new grant.

use std::fmt;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{Clock, SessionToken};
use lar_domain::cloudflare::{CloudflareOAuth, OAUTH_SCOPES};

use super::{
    ConnectOutcome, ConnectRequest, ConnectTunnel, CredentialService, OAuthPending,
    credential_worker::{make_grant, missing_scope, refused, revoke},
    oauth_pending::unavailable,
};

/// Authorization response supplied by the browser.
pub struct OAuthCallback {
    /// One-use state from the authorization request.
    pub state: String,
    /// Authorization code for a successful consent.
    pub code: Option<String>,
    /// Provider error code for an unsuccessful consent.
    pub error: Option<String>,
    /// Issuer, when the provider includes it.
    pub iss: Option<String>,
}

impl fmt::Debug for OAuthCallback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OAuthCallback").finish_non_exhaustive()
    }
}

/// Completes consent, checks the saved tunnel and connects with the grant.
#[derive(Clone)]
pub struct FinishCloudflareOAuth {
    oauth: Arc<dyn CloudflareOAuth>,
    pending: OAuthPending,
    credentials: CredentialService,
    connect: ConnectTunnel,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for FinishCloudflareOAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FinishCloudflareOAuth").finish_non_exhaustive()
    }
}

impl FinishCloudflareOAuth {
    /// Shares the authorization state and the credential worker.
    pub fn new(
        oauth: Arc<dyn CloudflareOAuth>,
        pending: OAuthPending,
        credentials: CredentialService,
        connect: ConnectTunnel,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            oauth,
            pending,
            credentials,
            connect,
            clock,
        }
    }

    /// Consumes the attempt and connects against Cloudflare. Run in a detached task.
    pub async fn execute(
        &self,
        session: &SessionToken,
        callback: OAuthCallback,
    ) -> Result<ConnectOutcome, DomainError> {
        let verifier = self.pending.take(session, &callback.state)?;
        if !self.oauth.available() {
            return Err(unavailable());
        }
        if callback
            .iss
            .as_deref()
            .is_some_and(|issuer| issuer != self.oauth.issuer())
        {
            return Err(refused());
        }
        match callback.error.as_deref() {
            Some("access_denied") => {
                return Err(DomainError::invalid(
                    "cloudflare_oauth_denied",
                    "Cloudflare consent was denied",
                ));
            }
            Some(_) => return Err(refused()),
            None => {}
        }
        let code = callback
            .code
            .filter(|code| !code.is_empty() && code.len() <= 8192)
            .ok_or_else(refused)?;
        let tokens = self.oauth.exchange(&code, &verifier).await?;
        if tokens.refresh.is_none()
            || tokens.scope.as_deref().is_some_and(|scope| {
                // The refresh token itself proves offline access, which providers may omit here.
                OAUTH_SCOPES
                    .iter()
                    .filter(|needed| **needed != "offline_access")
                    .any(|needed| !scope.split_ascii_whitespace().any(|given| given == *needed))
            })
        {
            if let Some(refresh) = tokens.refresh.as_ref() {
                revoke(self.oauth.as_ref(), refresh).await;
            } else if self.oauth.revoke_access(&tokens.access).await.is_err() {
                tracing::warn!("could not revoke a Cloudflare OAuth access token");
            }
            return Err(missing_scope());
        }
        let grant = make_grant(tokens, self.clock.now())?;
        let _turn = self.connect.lock().acquire().await;
        if let Err(error) = self.connect.check_saved_tunnel(&grant.access).await {
            revoke(self.oauth.as_ref(), &grant.refresh).await;
            return Err(error);
        }
        if let Err(error) = self.credentials.replace_grant(grant.clone()).await {
            revoke(self.oauth.as_ref(), &grant.refresh).await;
            return Err(error);
        }
        self.connect.execute_locked(ConnectRequest::default()).await
    }
}
