//! Token lookup and password checks shared by the public use cases.

use std::sync::Arc;
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::share_links::{ShareLink, ShareLinkRepository, ShareToken};

/// Finds the link behind a token and decides whether a visitor may see it.
#[derive(Clone)]
pub struct ShareAccess {
    repo: Arc<dyn ShareLinkRepository>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for ShareAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShareAccess").finish_non_exhaustive()
    }
}

/// The one answer for unknown, malformed, expired, revoked and used-up tokens,
/// so a visitor cannot tell them apart.
pub(super) fn not_found() -> DomainError {
    DomainError::NotFound("share link".into())
}

/// A shared item that was moved, deleted or points outside what may be shared
/// becomes the uniform `not_found`, so its path never reaches a visitor.
pub(super) fn hide_missing(e: DomainError) -> DomainError {
    match e {
        DomainError::NotFound(_) | DomainError::Forbidden => not_found(),
        other => other,
    }
}

impl ShareAccess {
    /// Builds the helper over the link store and the clock.
    pub fn new(repo: Arc<dyn ShareLinkRepository>, clock: Arc<dyn Clock>) -> Self {
        Self { repo, clock }
    }

    pub(super) fn repo(&self) -> &dyn ShareLinkRepository {
        &*self.repo
    }

    pub(super) fn now(&self) -> SystemTime {
        self.clock.now()
    }

    /// The link of `token` whatever its state, or the uniform `NotFound`.
    pub(super) async fn find(&self, token: &str) -> Result<ShareLink, DomainError> {
        let token = ShareToken::parse(token).ok_or_else(not_found)?;
        self.repo.find_by_token(&token).await?.ok_or_else(not_found)
    }

    /// The link of `token` when it is active at `now` (live, downloads left).
    pub(super) async fn active(&self, token: &str, now: SystemTime) -> Result<ShareLink, DomainError> {
        let link = self.find(token).await?;
        if !link.is_active(now) {
            return Err(not_found());
        }
        Ok(link)
    }

    /// Whether the visitor may see the target: no password, or a valid grant.
    pub(super) async fn is_unlocked(
        &self,
        link: &ShareLink,
        grant: Option<&ShareToken>,
        now: SystemTime,
    ) -> Result<bool, DomainError> {
        if !link.has_password() {
            return Ok(true);
        }
        match grant {
            Some(grant) => self.repo.has_grant(link.id, grant, now).await,
            None => Ok(false),
        }
    }

    /// Like [`Self::is_unlocked`], failing with `Unauthorized` when locked.
    pub(super) async fn ensure_unlocked(
        &self,
        link: &ShareLink,
        grant: Option<&ShareToken>,
        now: SystemTime,
    ) -> Result<(), DomainError> {
        if self.is_unlocked(link, grant, now).await? {
            Ok(())
        } else {
            Err(DomainError::Unauthorized)
        }
    }
}
