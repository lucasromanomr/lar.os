use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::api_tokens::ApiTokenStore;

/// Use case: delete one of one's own tokens; it stops working at once.
#[derive(Clone)]
pub struct RevokeApiToken {
    store: Arc<dyn ApiTokenStore>,
}

impl std::fmt::Debug for RevokeApiToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RevokeApiToken").finish_non_exhaustive()
    }
}

impl RevokeApiToken {
    pub fn new(store: Arc<dyn ApiTokenStore>) -> Self {
        Self { store }
    }

    /// `NotFound` for an unknown id or someone else's token, so ids reveal nothing.
    pub async fn execute(&self, user_id: i64, id: i64) -> Result<(), DomainError> {
        self.store.revoke(user_id, id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api_tokens::fakes::MemoryTokens;
    use crate::api_tokens::{CreateApiToken, NewTokenRequest};
    use crate::auth::fakes::{CountingTokens, FakeClock};
    use lar_domain::api_tokens::{ApiTokenLifetime, ApiTokenName, ApiTokenScope};
    use lar_domain::auth::Clock;

    #[tokio::test]
    async fn revokes_only_own_tokens() {
        let store = Arc::new(MemoryTokens::default());
        let clock = Arc::new(FakeClock::default());
        let create = CreateApiToken::new(store.clone(), Arc::new(CountingTokens::default()), clock.clone());
        let made = create
            .execute(
                2,
                NewTokenRequest {
                    name: ApiTokenName::parse("script").unwrap(),
                    scope: ApiTokenScope::Act,
                    options: Default::default(),
                    lifetime: ApiTokenLifetime::days(None).unwrap(),
                },
            )
            .await
            .unwrap();
        let revoke = RevokeApiToken::new(store.clone());
        let err = revoke.execute(1, made.token.id).await.unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)));
        revoke.execute(2, made.token.id).await.unwrap();
        assert!(
            store
                .authenticate(&made.secret, clock.now())
                .await
                .unwrap()
                .is_none()
        );
    }
}
