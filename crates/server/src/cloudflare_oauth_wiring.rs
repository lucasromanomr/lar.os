//! Composition of the shared Cloudflare credential and the browser OAuth flow.

use std::sync::Arc;
use std::time::Duration;

use lar_api::cloudflare::CloudflareOAuthState;
use lar_application::cloudflare::{
    ConnectTunnel, CredentialService, FinishCloudflareOAuth, OAuthPending, StartCloudflareOAuth,
};
use lar_domain::cloudflare::CloudflareOAuth;
use lar_domain::notifications::Notifier;
use lar_infrastructure::SqlitePool;
use lar_infrastructure::auth::{OsTokenSource, SystemClock};
use lar_infrastructure::cloudflare::{CloudflareOAuthConfig, CloudflareOAuthHttp, SqliteCredentialStore};
use tokio_util::sync::CancellationToken;

/// The LarOS client registered with Cloudflare. It is public and safe to keep in the code: every
/// sign-in link shows it, it has no secret, and each sign-in depends on PKCE and the fixed redirect.
const CLIENT_ID: &str = "bb73203bdde8b75c4c520583d3600de9";
const REDIRECT_URI: &str = "https://larosapp.lucasromano.me/connect/cloudflare/";
const ISSUER: &str = "https://dash.cloudflare.com";

/// Shared pieces for ACME, publishing and the browser's OAuth flow.
pub struct CloudflareSignIn {
    /// Single credential used throughout the server.
    pub credentials: Arc<CredentialService>,
    oauth: Arc<dyn CloudflareOAuth>,
    pending: OAuthPending,
}

impl std::fmt::Debug for CloudflareSignIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudflareSignIn").finish_non_exhaustive()
    }
}

impl CloudflareSignIn {
    /// Starts the credential worker and hourly keep-alive.
    pub fn build(
        db: SqlitePool,
        notifier: Arc<dyn Notifier>,
        shutdown: CancellationToken,
    ) -> anyhow::Result<Self> {
        let oauth = Arc::new(CloudflareOAuthHttp::new(CloudflareOAuthConfig {
            client_id: CLIENT_ID.into(),
            redirect_uri: REDIRECT_URI.into(),
            issuer: ISSUER.into(),
            authorization_url: format!("{ISSUER}/oauth2/auth").parse()?,
            token_url: format!("{ISSUER}/oauth2/token").parse()?,
            revoke_url: format!("{ISSUER}/oauth2/revoke").parse()?,
        })?);
        let clock = Arc::new(SystemClock);
        let pending = OAuthPending::new(clock.clone(), Arc::new(OsTokenSource));
        let (credentials, worker) = CredentialService::new(
            Arc::new(SqliteCredentialStore::new(db)),
            oauth.clone(),
            clock,
            notifier,
        );
        // The router owns the handles. The worker finishes queued writes if a request leaves.
        tokio::spawn(worker.run());
        let credentials = Arc::new(credentials);
        let keep_alive = credentials.clone();
        super::spawn_every(
            "Cloudflare OAuth grant",
            Duration::from_secs(3600),
            shutdown,
            move || {
                let keep_alive = keep_alive.clone();
                async move { keep_alive.keep_alive().await }
            },
        );
        Ok(Self {
            credentials,
            oauth,
            pending,
        })
    }

    /// Wires the same Connect use case used when an administrator supplies a key.
    pub fn state(&self, connect: ConnectTunnel) -> CloudflareOAuthState {
        CloudflareOAuthState {
            start: StartCloudflareOAuth::new(self.oauth.clone(), self.pending.clone()),
            finish: FinishCloudflareOAuth::new(
                self.oauth.clone(),
                self.pending.clone(),
                self.credentials.as_ref().clone(),
                connect,
                Arc::new(SystemClock),
            ),
            credentials: self.credentials.as_ref().clone(),
        }
    }
}
