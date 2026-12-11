//! In-memory token store shared by the use-case tests.
#![allow(clippy::unwrap_used)]

use std::sync::Mutex;
use std::time::SystemTime;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::api_tokens::{
    ApiToken, ApiTokenGrant, ApiTokenOptions, ApiTokenSecret, ApiTokenStore, NewApiToken,
};
use lar_domain::auth::{Role, User, Username};

/// Tokens with their owner id and digest, in creation order.
#[derive(Debug, Default)]
pub struct MemoryTokens(pub Mutex<Vec<(i64, [u8; 32], ApiToken)>>);

#[async_trait]
impl ApiTokenStore for MemoryTokens {
    async fn create(&self, new: NewApiToken, limit: usize) -> Result<ApiToken, DomainError> {
        let mut all = self.0.lock().unwrap();
        if all.iter().filter(|(u, ..)| *u == new.user_id).count() >= limit {
            return Err(DomainError::conflict("api_tokens_limit", "too many tokens"));
        }
        let token = ApiToken {
            id: i64::try_from(all.len()).unwrap() + 1,
            name: new.name,
            scope: new.scope,
            options: new.options,
            hint: new.secret.hint(),
            created_at: new.created_at,
            expires_at: new.expires_at,
            last_used_at: None,
        };
        all.push((new.user_id, new.secret.digest(), token.clone()));
        Ok(token)
    }
    async fn list(&self, user_id: i64) -> Result<Vec<ApiToken>, DomainError> {
        let all = self.0.lock().unwrap();
        Ok(all
            .iter()
            .rev()
            .filter(|(u, ..)| *u == user_id)
            .map(|(.., t)| t.clone())
            .collect())
    }
    async fn set_options(
        &self,
        user_id: i64,
        id: i64,
        options: ApiTokenOptions,
    ) -> Result<ApiToken, DomainError> {
        let mut all = self.0.lock().unwrap();
        let (_, _, token) = all
            .iter_mut()
            .find(|(u, _, t)| *u == user_id && t.id == id)
            .ok_or_else(|| DomainError::NotFound("token".into()))?;
        token.options = options;
        Ok(token.clone())
    }
    async fn revoke(&self, user_id: i64, id: i64) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let before = all.len();
        all.retain(|(u, _, t)| !(*u == user_id && t.id == id));
        if all.len() == before {
            return Err(DomainError::NotFound("token".into()));
        }
        Ok(())
    }
    async fn authenticate(
        &self,
        secret: &ApiTokenSecret,
        now: SystemTime,
    ) -> Result<Option<(User, ApiTokenGrant)>, DomainError> {
        let mut all = self.0.lock().unwrap();
        let digest = secret.digest();
        let Some((user_id, _, token)) = all.iter_mut().find(|(_, d, t)| *d == digest && !t.expired(now))
        else {
            return Ok(None);
        };
        token.last_used_at = Some(now);
        let user = User {
            id: *user_id,
            username: Username::parse("lucas").unwrap(),
            role: Role::Admin,
        };
        Ok(Some((
            user,
            ApiTokenGrant {
                token_id: token.id,
                scope: token.scope,
                options: token.options,
            },
        )))
    }
}
