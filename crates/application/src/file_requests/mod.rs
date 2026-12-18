//! Create and manage expiring, upload-only links. No guest operation can read Files.
mod receive;
mod reservations;

use lar_domain::{
    DomainError,
    auth::{Clock, TokenSource},
    file_requests::{FileRequest, Limits, RequestStore, missing},
    notifications::Notifier,
    share_links::ShareToken,
};
use reservations::Reservations;
use std::{sync::Arc, time::UNIX_EPOCH};

/// Owner operations and public delivery share the same quota and revocation state.
#[derive(Clone)]
pub struct FileRequests {
    store: Arc<dyn RequestStore>,
    clock: Arc<dyn Clock>,
    tokens: Arc<dyn TokenSource>,
    notifier: Arc<dyn Notifier>,
    transfers: Reservations,
}

impl std::fmt::Debug for FileRequests {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileRequests").finish_non_exhaustive()
    }
}

impl FileRequests {
    /// Build one service per server to bound concurrent public writes.
    pub fn new(
        store: Arc<dyn RequestStore>,
        clock: Arc<dyn Clock>,
        tokens: Arc<dyn TokenSource>,
        notifier: Arc<dyn Notifier>,
    ) -> Self {
        Self {
            store,
            clock,
            tokens,
            notifier,
            transfers: Reservations::default(),
        }
    }

    /// The creation response is the only place the administrator gets the link.
    pub async fn create(&self, limits: Limits) -> Result<(FileRequest, ShareToken), DomainError> {
        let limits = limits.validate()?;
        let token = ShareToken::from_bytes(*self.tokens.new_token()?.as_bytes());
        let row = self
            .store
            .create(&token, limits, self.now() + limits.lifetime)
            .await?;
        Ok((row, token))
    }

    /// The private list and each request's current availability.
    pub async fn list(&self) -> Result<Vec<(FileRequest, bool)>, DomainError> {
        let rows = self.store.list().await?;
        let now = self.now();
        Ok(rows
            .into_iter()
            .map(|r| {
                let active = r.active(now);
                (r, active)
            })
            .collect())
    }

    /// Invalidate the upload capability immediately.
    pub async fn revoke(&self, id: i64) -> Result<(), DomainError> {
        self.store.revoke(id).await
    }

    /// Return only the size limit and deadline to the visitor.
    pub async fn preview(&self, token: &ShareToken) -> Result<(i64, i64), DomainError> {
        let r = self.active(token).await?;
        Ok((r.per_file, r.expires_at))
    }

    async fn active(&self, token: &ShareToken) -> Result<FileRequest, DomainError> {
        let r = self.store.find(token).await?;
        if !r.active(self.now()) {
            return Err(missing());
        }
        Ok(r)
    }

    fn now(&self) -> i64 {
        self.clock
            .now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            .try_into()
            .unwrap_or(i64::MAX / 2)
    }
}
