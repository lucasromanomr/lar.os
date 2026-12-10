use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{Clock, PasswordHasher, TokenSource};
use lar_domain::files::EntryKind;
use lar_domain::share_links::{
    NewShareLink, PasswordHash, ShareContent, ShareLink, ShareLinkDraft, ShareLinkInput, ShareLinkRepository,
    ShareToken,
};

/// A new link and its secret token, which is never shown again.
#[derive(Debug, Clone)]
pub struct CreatedShareLink {
    pub link: ShareLink,
    pub token: ShareToken,
}

/// Use case: make a public link to an existing file or folder.
#[derive(Clone)]
pub struct CreateShareLink {
    repo: Arc<dyn ShareLinkRepository>,
    content: Arc<dyn ShareContent>,
    hasher: Arc<dyn PasswordHasher>,
    tokens: Arc<dyn TokenSource>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for CreateShareLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateShareLink").finish_non_exhaustive()
    }
}

impl CreateShareLink {
    /// Wires the use case to its ports.
    pub fn new(
        repo: Arc<dyn ShareLinkRepository>,
        content: Arc<dyn ShareContent>,
        hasher: Arc<dyn PasswordHasher>,
        tokens: Arc<dyn TokenSource>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            repo,
            content,
            hasher,
            tokens,
            clock,
        }
    }

    /// Validates `input`, checks the target exists inside the files root,
    /// hashes the password and saves the link under a fresh random token.
    pub async fn execute(&self, input: ShareLinkInput) -> Result<CreatedShareLink, DomainError> {
        let new = NewShareLink::parse(input)?;
        let entry = self.content.stat(&new.path).await?;
        let is_folder = match entry.kind {
            EntryKind::Dir => true,
            EntryKind::File => false,
            EntryKind::Symlink => return Err(DomainError::Invalid("a broken link cannot be shared".into())),
        };
        let password = match &new.password {
            Some(p) => Some(PasswordHash(self.hasher.hash(p).await?)),
            None => None,
        };
        let token = ShareToken::from_bytes(*self.tokens.new_token()?.as_bytes());
        let now = self.clock.now();
        let draft = ShareLinkDraft {
            path: new.path,
            is_folder,
            created_at: now,
            expires_at: new.expires_in.map(|d| now + d),
            password,
            max_downloads: new.max_downloads,
        };
        let link = self.repo.create(&token, &draft).await?;
        Ok(CreatedShareLink { link, token })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::share_links::fakes::Fakes;

    fn input(path: &str, password: Option<&str>) -> ShareLinkInput {
        ShareLinkInput {
            path: path.into(),
            expires_in_seconds: Some(3600),
            password: password.map(Into::into),
            max_downloads: Some(3),
        }
    }

    #[tokio::test]
    async fn saves_a_hashed_password_and_the_expiry() {
        let f = Fakes::default();
        let created = f
            .create()
            .execute(input("Photos", Some("long enough")))
            .await
            .unwrap();
        assert!(created.link.is_folder);
        assert_eq!(
            created.link.password,
            Some(PasswordHash("hashed:long enough".into()))
        );
        assert_eq!(
            created.link.expires_at,
            Some(f.clock.now() + Duration::from_secs(3600))
        );
        assert_eq!(created.link.max_downloads, Some(3));
        let found = f.repo.find_by_token(&created.token).await.unwrap().unwrap();
        assert_eq!(found, created.link);
    }

    #[tokio::test]
    async fn files_are_not_folders_and_missing_items_fail() {
        let f = Fakes::default();
        assert!(
            !f.create()
                .execute(input("a.txt", None))
                .await
                .unwrap()
                .link
                .is_folder
        );
        let err = f.create().execute(input("missing.txt", None)).await.unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)));
        let err = f.create().execute(input("", None)).await.unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)));
    }

    #[tokio::test]
    async fn every_link_gets_its_own_token() {
        let f = Fakes::default();
        let a = f.create().execute(input("a.txt", None)).await.unwrap();
        let b = f.create().execute(input("a.txt", None)).await.unwrap();
        assert_ne!(a.token, b.token);
    }
}
