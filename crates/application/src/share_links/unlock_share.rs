use std::net::IpAddr;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{ClientNetwork, PasswordHasher, TokenSource};
use lar_domain::share_links::{ShareToken, UNLOCK_TTL};

use super::ShareAccess;
use super::attempts::Attempts;

/// Use case (public): trade the right password for a short-lived grant.
#[derive(Clone)]
pub struct UnlockShare {
    access: ShareAccess,
    hasher: Arc<dyn PasswordHasher>,
    tokens: Arc<dyn TokenSource>,
    attempts: Attempts,
}

impl std::fmt::Debug for UnlockShare {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UnlockShare").finish_non_exhaustive()
    }
}

impl UnlockShare {
    /// Wires the use case to its ports, with an empty attempt budget.
    pub fn new(access: ShareAccess, hasher: Arc<dyn PasswordHasher>, tokens: Arc<dyn TokenSource>) -> Self {
        Self {
            access,
            hasher,
            tokens,
            attempts: Attempts::default(),
        }
    }

    /// A grant valid for [`UNLOCK_TTL`] on this link only. Wrong password:
    /// `Unauthorized`; five failures per link and `client` in 15 minutes:
    /// `RateLimited`, even for the right password, until the window passes.
    pub async fn execute(
        &self,
        token: &str,
        password: &str,
        client: IpAddr,
    ) -> Result<ShareToken, DomainError> {
        let now = self.access.now();
        let link = self.access.active(token, now).await?;
        let Some(hash) = &link.password else {
            return Err(DomainError::Conflict("this link has no password".into()));
        };
        let key = (link.id, ClientNetwork::of(client));
        self.attempts.begin(key, now)?;
        if !self.hasher.verify(password, Some(&hash.0)).await? {
            return Err(DomainError::Unauthorized);
        }
        self.attempts.clear(key);
        let grant = ShareToken::from_bytes(*self.tokens.new_token()?.as_bytes());
        self.access
            .repo()
            .add_grant(link.id, &grant, now, now + UNLOCK_TTL)
            .await?;
        Ok(grant)
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use super::super::attempts::{MAX_FAILURES, WINDOW};
    use super::*;
    use crate::share_links::fakes::Fakes;

    #[tokio::test]
    async fn wrong_passwords_lock_out_one_client_on_one_link() {
        let f = Fakes::default();
        let token = f.link("a.txt", Some("long enough"), None).await.to_text();
        let other_link = f.link("a.txt", Some("long enough"), None).await.to_text();
        let unlock = f.unlock();
        for _ in 0..MAX_FAILURES {
            let err = unlock.execute(&token, "wrong one", f.ip()).await.unwrap_err();
            assert!(matches!(err, DomainError::Unauthorized));
        }
        let err = unlock.execute(&token, "long enough", f.ip()).await.unwrap_err();
        assert!(matches!(err, DomainError::RateLimited));
        let elsewhere = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 9));
        assert!(unlock.execute(&token, "long enough", elsewhere).await.is_ok());
        assert!(unlock.execute(&other_link, "long enough", f.ip()).await.is_ok());
        f.clock.advance(WINDOW);
        assert!(unlock.execute(&token, "long enough", f.ip()).await.is_ok());
    }

    #[tokio::test]
    async fn grants_expire_and_belong_to_one_link() {
        let f = Fakes::default();
        let token = f.link("a.txt", Some("long enough"), None).await;
        let other = f.link("a.txt", Some("long enough"), None).await;
        let grant = f
            .unlock()
            .execute(&token.to_text(), "long enough", f.ip())
            .await
            .unwrap();
        assert!(
            !f.open()
                .execute(&other.to_text(), Some(&grant))
                .await
                .unwrap()
                .item
                .is_some()
        );
        f.clock.advance(UNLOCK_TTL);
        assert!(
            f.open()
                .execute(&token.to_text(), Some(&grant))
                .await
                .unwrap()
                .locked
        );
    }

    #[tokio::test]
    async fn links_without_password_cannot_be_unlocked() {
        let f = Fakes::default();
        let token = f.link("a.txt", None, None).await.to_text();
        let err = f.unlock().execute(&token, "whatever1", f.ip()).await.unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)));
    }
}
