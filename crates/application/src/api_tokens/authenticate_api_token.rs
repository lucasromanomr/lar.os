use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::api_tokens::{ApiTokenGrant, ApiTokenSecret, ApiTokenStore};
use lar_domain::auth::{Clock, User};

/// Use case: who a token acts for, and with what grant. Unknown, revoked or expired →
/// `Unauthorized`, the same answer as a bad session.
#[derive(Clone)]
pub struct AuthenticateApiToken {
    store: Arc<dyn ApiTokenStore>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for AuthenticateApiToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthenticateApiToken").finish_non_exhaustive()
    }
}

impl AuthenticateApiToken {
    pub fn new(store: Arc<dyn ApiTokenStore>, clock: Arc<dyn Clock>) -> Self {
        Self { store, clock }
    }

    pub async fn execute(&self, secret: &ApiTokenSecret) -> Result<(User, ApiTokenGrant), DomainError> {
        self.store
            .authenticate(secret, self.clock.now())
            .await?
            .ok_or(DomainError::Unauthorized)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::api_tokens::fakes::MemoryTokens;
    use crate::api_tokens::{CreateApiToken, NewTokenRequest};
    use crate::auth::fakes::{CountingTokens, FakeClock};
    use lar_domain::api_tokens::{ApiTokenLifetime, ApiTokenName, ApiTokenScope};

    #[tokio::test]
    async fn an_expired_token_no_longer_works() {
        let store = Arc::new(MemoryTokens::default());
        let clock = Arc::new(FakeClock::default());
        let create = CreateApiToken::new(store.clone(), Arc::new(CountingTokens::default()), clock.clone());
        let made = create
            .execute(
                1,
                NewTokenRequest {
                    name: ApiTokenName::parse("week").unwrap(),
                    scope: ApiTokenScope::Read,
                    options: Default::default(),
                    lifetime: ApiTokenLifetime::days(Some(7)).unwrap(),
                },
            )
            .await
            .unwrap();
        let auth = AuthenticateApiToken::new(store, clock.clone());
        assert!(auth.execute(&made.secret).await.is_ok());
        clock.advance(Duration::from_secs(7 * 86_400));
        assert!(matches!(
            auth.execute(&made.secret).await,
            Err(DomainError::Unauthorized)
        ));
    }
}
