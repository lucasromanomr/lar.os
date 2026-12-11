use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::api_tokens::{
    ApiToken, ApiTokenLifetime, ApiTokenName, ApiTokenOptions, ApiTokenScope, ApiTokenSecret, ApiTokenStore,
    MAX_TOKENS_PER_USER, NewApiToken,
};
use lar_domain::auth::{Clock, TokenSource};

/// What the person asks for when making a token.
#[derive(Debug)]
pub struct NewTokenRequest {
    pub name: ApiTokenName,
    pub scope: ApiTokenScope,
    pub options: ApiTokenOptions,
    pub lifetime: ApiTokenLifetime,
}

/// A token just made, with the secret shown this once.
#[derive(Debug)]
pub struct CreatedApiToken {
    pub token: ApiToken,
    pub secret: ApiTokenSecret,
}

/// Use case: make a token for one's own account.
#[derive(Clone)]
pub struct CreateApiToken {
    store: Arc<dyn ApiTokenStore>,
    random: Arc<dyn TokenSource>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for CreateApiToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateApiToken").finish_non_exhaustive()
    }
}

impl CreateApiToken {
    pub fn new(store: Arc<dyn ApiTokenStore>, random: Arc<dyn TokenSource>, clock: Arc<dyn Clock>) -> Self {
        Self { store, random, clock }
    }

    /// Fails with `api_tokens_limit` once the account holds [`MAX_TOKENS_PER_USER`].
    pub async fn execute(
        &self,
        user_id: i64,
        request: NewTokenRequest,
    ) -> Result<CreatedApiToken, DomainError> {
        // The session token source gives 32 unpredictable bytes; a token needs the same.
        let secret = ApiTokenSecret::from_bytes(*self.random.new_token()?.as_bytes());
        let now = self.clock.now();
        let new = NewApiToken {
            user_id,
            name: request.name,
            scope: request.scope,
            options: request.options,
            secret: secret.clone(),
            created_at: now,
            expires_at: request.lifetime.expires_at(now),
        };
        let token = self.store.create(new, MAX_TOKENS_PER_USER).await?;
        Ok(CreatedApiToken { token, secret })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api_tokens::fakes::MemoryTokens;
    use crate::auth::fakes::{CountingTokens, FakeClock};

    fn request(days: Option<u16>) -> NewTokenRequest {
        NewTokenRequest {
            name: ApiTokenName::parse("Claude").unwrap(),
            scope: ApiTokenScope::Read,
            options: ApiTokenOptions::default(),
            lifetime: ApiTokenLifetime::days(days).unwrap(),
        }
    }

    #[tokio::test]
    async fn makes_a_token_whose_secret_signs_in() {
        let store = Arc::new(MemoryTokens::default());
        let clock = Arc::new(FakeClock::default());
        let create = CreateApiToken::new(store.clone(), Arc::new(CountingTokens::default()), clock.clone());
        let made = create.execute(1, request(Some(30))).await.unwrap();
        assert_eq!(made.token.hint, made.secret.hint());
        assert!(made.token.expires_at.is_some());
        let (user, grant) = store
            .authenticate(&made.secret, clock.now())
            .await
            .unwrap()
            .unwrap();
        assert_eq!((user.id, grant.scope), (1, ApiTokenScope::Read));
    }

    #[tokio::test]
    async fn stops_at_the_limit() {
        let store = Arc::new(MemoryTokens::default());
        let create = CreateApiToken::new(
            store,
            Arc::new(CountingTokens::default()),
            Arc::new(FakeClock::default()),
        );
        for _ in 0..MAX_TOKENS_PER_USER {
            create.execute(1, request(None)).await.unwrap();
        }
        let err = create.execute(1, request(None)).await.unwrap_err();
        assert_eq!(err.code(), Some("api_tokens_limit"));
        create.execute(2, request(None)).await.unwrap();
    }
}
