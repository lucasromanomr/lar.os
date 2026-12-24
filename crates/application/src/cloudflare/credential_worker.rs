//! One turn at a time for refresh, grant replacement and revocation.

use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use futures_channel::mpsc;
use futures_util::StreamExt;
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    CloudflareCredentialStore, CloudflareOAuth, OAuthGrant, OAuthTokens, RefreshOutcome, RefreshToken,
    SavedCredential,
};
use lar_domain::notifications::{Category, Level, NewNotification, Notifier};

use super::{credential_service::Command, oauth_pending::unavailable};

const REFRESH_WINDOW: Duration = Duration::from_secs(5 * 60);
const REFRESH_BACKOFF: Duration = Duration::from_secs(60);
const KEEP_ALIVE: Duration = Duration::from_secs(24 * 60 * 60);
const RECONNECT: &str = "cloudflare_reconnect_needed";
const RECONNECT_MESSAGE: &str = "Sign in to Cloudflare again to manage the tunnel and DNS.";

enum Update {
    Rotated,
    Reconnect,
}

/// Runs credential mutations without tying their lifetime to a caller's request.
pub struct CredentialWorker {
    store: Arc<dyn CloudflareCredentialStore>,
    oauth: Arc<dyn CloudflareOAuth>,
    clock: Arc<dyn Clock>,
    notifier: Arc<dyn Notifier>,
    receiver: mpsc::Receiver<Command>,
    pending_save: Option<(OAuthGrant, Update)>,
    retry_after: Option<Instant>,
}

impl std::fmt::Debug for CredentialWorker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CredentialWorker").finish_non_exhaustive()
    }
}

impl CredentialWorker {
    pub(super) fn new(
        store: Arc<dyn CloudflareCredentialStore>,
        oauth: Arc<dyn CloudflareOAuth>,
        clock: Arc<dyn Clock>,
        notifier: Arc<dyn Notifier>,
        receiver: mpsc::Receiver<Command>,
    ) -> Self {
        Self {
            store,
            oauth,
            clock,
            notifier,
            receiver,
            pending_save: None,
            retry_after: None,
        }
    }

    /// Processes commands in order until all handles have been dropped.
    pub async fn run(mut self) {
        while let Some(command) = self.receiver.next().await {
            match command {
                Command::Token(reply) => {
                    let _ = reply.send(self.token().await);
                }
                Command::KeepAlive(reply) => {
                    let _ = reply.send(self.keep_alive().await);
                }
                Command::ReplaceKey(key, reply) => {
                    let _ = reply.send(self.replace_key(&key).await);
                }
                Command::ReplaceGrant(grant, reply) => {
                    let _ = reply.send(self.replace_grant(&grant).await);
                }
                Command::Disconnect(reply) => {
                    let _ = reply.send(self.disconnect().await);
                }
                Command::Forget(reply) => {
                    let _ = reply.send(self.forget().await);
                }
            }
        }
    }

    async fn load(&mut self) -> Result<SavedCredential, DomainError> {
        self.flush_pending().await?;
        self.store.load().await
    }

    async fn token(&mut self) -> Result<Option<ApiToken>, DomainError> {
        let mut grant = match self.load().await? {
            SavedCredential::None => return Ok(None),
            SavedCredential::ApiKey(key) => return Ok(Some(key)),
            SavedCredential::OAuth(grant) => grant,
            SavedCredential::UnreadableOAuth => return Err(reconnect_needed()),
        };
        if grant.reconnect_needed {
            return Err(reconnect_needed());
        }
        if grant.remaining(self.clock.now()) >= REFRESH_WINDOW {
            return Ok(Some(grant.access));
        }
        let failure = match self.refresh(&grant).await {
            Ok(Some(access)) => return Ok(Some(access)),
            Ok(None) => {
                grant.reconnect_needed = true;
                self.pending_save = Some((grant.clone(), Update::Reconnect));
                self.flush_pending().await?;
                reconnect_needed()
            }
            Err(error) if self.pending_save.is_some() => return Err(error),
            Err(error) => error,
        };
        if grant.remaining(self.clock.now()).is_zero() {
            return Err(failure);
        }
        Ok(Some(grant.access))
    }

    async fn keep_alive(&mut self) -> Result<bool, DomainError> {
        let SavedCredential::OAuth(mut grant) = self.load().await? else {
            return Ok(false);
        };
        let due = self
            .clock
            .now()
            .duration_since(grant.obtained_at)
            .is_ok_and(|age| age > KEEP_ALIVE);
        if grant.reconnect_needed || !due {
            return Ok(false);
        }
        if self.refresh(&grant).await?.is_some() {
            return Ok(true);
        }
        grant.reconnect_needed = true;
        self.pending_save = Some((grant, Update::Reconnect));
        self.flush_pending().await?;
        Ok(false)
    }

    async fn refresh(&mut self, grant: &OAuthGrant) -> Result<Option<ApiToken>, DomainError> {
        if self.retry_after.is_some_and(|retry| Instant::now() < retry) {
            return Err(unavailable());
        }
        let result = self.request_refresh(grant).await;
        self.retry_after = result.is_err().then(|| Instant::now() + REFRESH_BACKOFF);
        let Some(rotated) = result.map_err(|_| unavailable())? else {
            return Ok(None);
        };
        let access = rotated.access.clone();
        // Keep the new pair even when SQLite is temporarily unable to save it.
        self.pending_save = Some((rotated, Update::Rotated));
        self.flush_pending().await?;
        Ok(Some(access))
    }

    async fn request_refresh(&self, grant: &OAuthGrant) -> Result<Option<OAuthGrant>, DomainError> {
        if !self.oauth.available() {
            return Err(unavailable());
        }
        let RefreshOutcome::Rotated(mut tokens) = self.oauth.refresh(&grant.refresh).await? else {
            return Ok(None);
        };
        // RFC 6749 section 6 allows the provider to keep the existing refresh token.
        tokens.refresh.get_or_insert_with(|| grant.refresh.clone());
        make_grant(tokens, self.clock.now()).map(Some)
    }

    async fn flush_pending(&mut self) -> Result<(), DomainError> {
        if let Some((grant, _)) = &self.pending_save {
            self.store.save_grant(grant).await?;
            if let Some((_, Update::Reconnect)) = self.pending_save.take() {
                self.notifier
                    .notify(NewNotification::new(
                        Category::System,
                        Level::Warning,
                        RECONNECT,
                        RECONNECT_MESSAGE,
                    ))
                    .await;
            }
        }
        Ok(())
    }

    async fn replace_grant(&mut self, grant: &OAuthGrant) -> Result<(), DomainError> {
        let old = self.load().await?;
        self.store.save_grant(grant).await?;
        self.retry_after = None;
        if let SavedCredential::OAuth(old) = old
            && old.refresh != grant.refresh
        {
            revoke(self.oauth.as_ref(), &old.refresh).await;
        }
        Ok(())
    }

    async fn replace_key(&mut self, key: &ApiToken) -> Result<(), DomainError> {
        let old = self.load().await?;
        self.store.save_key(key).await?;
        self.retry_after = None;
        self.revoke_old(old).await;
        Ok(())
    }

    async fn disconnect(&mut self) -> Result<(), DomainError> {
        let old = self.load().await?;
        if matches!(&old, SavedCredential::OAuth(_) | SavedCredential::UnreadableOAuth) {
            self.store.clear_grant().await?;
            self.retry_after = None;
            self.revoke_old(old).await;
        }
        Ok(())
    }

    async fn forget(&mut self) -> Result<(), DomainError> {
        let old = self.load().await;
        self.store.clear().await?;
        self.retry_after = None;
        self.revoke_old(old?).await;
        Ok(())
    }

    async fn revoke_old(&self, old: SavedCredential) {
        if let SavedCredential::OAuth(grant) = old {
            revoke(self.oauth.as_ref(), &grant.refresh).await;
        }
    }
}

pub(super) fn make_grant(tokens: OAuthTokens, now: SystemTime) -> Result<OAuthGrant, DomainError> {
    let refresh = tokens.refresh.ok_or_else(missing_scope)?;
    let expires_at = now.checked_add(tokens.lifetime).ok_or_else(refused)?;
    Ok(OAuthGrant {
        access: tokens.access,
        refresh,
        expires_at,
        obtained_at: now,
        reconnect_needed: false,
    })
}

pub(super) async fn revoke(oauth: &dyn CloudflareOAuth, token: &RefreshToken) {
    if oauth.revoke(token).await.is_err() {
        tracing::warn!("could not revoke a Cloudflare OAuth grant");
    }
}

pub(super) fn missing_scope() -> DomainError {
    DomainError::invalid(
        "cloudflare_oauth_missing_scope",
        "Cloudflare did not grant all required permissions",
    )
}

pub(super) fn refused() -> DomainError {
    DomainError::invalid("cloudflare_oauth_refused", "Cloudflare sign-in was refused")
}

fn reconnect_needed() -> DomainError {
    DomainError::unavailable_rule(RECONNECT, RECONNECT_MESSAGE)
}

#[cfg(test)]
#[path = "credential_worker_tests.rs"]
mod tests;
