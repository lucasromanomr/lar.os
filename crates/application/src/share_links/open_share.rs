use std::sync::Arc;
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::files::Entry;
use lar_domain::share_links::{ShareContent, ShareToken};

use super::ShareAccess;
use super::access::not_found;

/// What a visitor sees when opening a link.
#[derive(Debug, Clone)]
pub struct SharedItem {
    /// A password is needed and the visitor has no grant yet.
    pub locked: bool,
    pub expires_at: Option<SystemTime>,
    /// The shared file or folder; `None` while locked.
    pub item: Option<Entry>,
}

/// Use case (public): describe the target of a link.
#[derive(Clone)]
pub struct OpenShare {
    access: ShareAccess,
    content: Arc<dyn ShareContent>,
}

impl std::fmt::Debug for OpenShare {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenShare").finish_non_exhaustive()
    }
}

impl OpenShare {
    /// Wires the use case to its ports.
    pub fn new(access: ShareAccess, content: Arc<dyn ShareContent>) -> Self {
        Self { access, content }
    }

    /// The uniform `NotFound` for any token that does not open an active link,
    /// including one whose item was moved away (its path is never revealed).
    pub async fn execute(&self, token: &str, grant: Option<&ShareToken>) -> Result<SharedItem, DomainError> {
        let now = self.access.now();
        let link = self.access.active(token, now).await?;
        let unlocked = self.access.is_unlocked(&link, grant, now).await?;
        let item = if unlocked {
            match self.content.stat(&link.path).await {
                Ok(entry) => Some(entry),
                Err(DomainError::NotFound(_) | DomainError::Forbidden) => return Err(not_found()),
                Err(e) => return Err(e),
            }
        } else {
            None
        };
        Ok(SharedItem {
            locked: !unlocked,
            expires_at: link.expires_at,
            item,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use lar_domain::share_links::ShareLinkRepository;

    use crate::share_links::fakes::Fakes;

    #[tokio::test]
    async fn open_link_shows_the_item() {
        let f = Fakes::default();
        let token = f.link("a.txt", None, None).await;
        let seen = f.open().execute(&token.to_text(), None).await.unwrap();
        assert!(!seen.locked);
        assert_eq!(seen.item.unwrap().name, "a.txt");
    }

    #[tokio::test]
    async fn password_hides_the_item_until_unlocked() {
        let f = Fakes::default();
        let token = f.link("a.txt", Some("long enough"), None).await;
        let seen = f.open().execute(&token.to_text(), None).await.unwrap();
        assert!(seen.locked && seen.item.is_none());
        let grant = f
            .unlock()
            .execute(&token.to_text(), "long enough", f.ip())
            .await
            .unwrap();
        let seen = f.open().execute(&token.to_text(), Some(&grant)).await.unwrap();
        assert!(!seen.locked && seen.item.is_some());
    }

    #[tokio::test]
    async fn unknown_expired_revoked_and_moved_look_the_same() {
        let f = Fakes::default();
        let expired = f.link("a.txt", None, Some(60)).await;
        let revoked = f.link("a.txt", None, None).await;
        let moved = f.link("a.txt", None, None).await;
        f.content.remove("a.txt");
        let revoked_id = f.repo.find_by_token(&revoked).await.unwrap().unwrap().id;
        f.repo.delete(revoked_id).await.unwrap();
        f.clock.advance(Duration::from_secs(61));
        let unknown = ShareToken::from_bytes([200; 32]).to_text();
        for token in [
            unknown,
            "garbage".into(),
            expired.to_text(),
            revoked.to_text(),
            moved.to_text(),
        ] {
            let err = f.open().execute(&token, None).await.unwrap_err();
            assert_eq!(err.to_string(), "share link not found", "{token}");
        }
    }
}
