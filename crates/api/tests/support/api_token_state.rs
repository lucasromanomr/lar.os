//! In-memory API tokens authenticated by the real bearer layer in tests.

use async_trait::async_trait;
use lar_api::api_tokens::ApiTokensState;
use lar_application::api_tokens::{
    AuthenticateApiToken, CreateApiToken, ListApiTokens, RevokeApiToken, SetApiTokenOptions,
};
use lar_domain::DomainError;
use lar_domain::api_tokens::{
    ApiToken, ApiTokenGrant, ApiTokenOptions, ApiTokenSecret, ApiTokenStore, NewApiToken,
};
use lar_domain::auth::{Clock, Role, SessionToken, TokenSource, User, Username};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

#[derive(Default)]
struct Tokens(Mutex<Vec<(i64, [u8; 32], ApiToken)>>);

#[async_trait]
impl ApiTokenStore for Tokens {
    async fn create(&self, new: NewApiToken, _: usize) -> Result<ApiToken, DomainError> {
        let mut all = self.0.lock().unwrap();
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
            .filter(|(u, ..)| *u == user_id)
            .map(|(.., t)| t.clone())
            .collect())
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
    async fn authenticate(
        &self,
        secret: &ApiTokenSecret,
        now: SystemTime,
    ) -> Result<Option<(User, ApiTokenGrant)>, DomainError> {
        let all = self.0.lock().unwrap();
        Ok(all
            .iter()
            .find(|(_, d, t)| *d == secret.digest() && !t.expired(now))
            .map(|(u, _, t)| {
                (
                    user(*u),
                    ApiTokenGrant {
                        token_id: t.id,
                        scope: t.scope,
                        options: t.options,
                    },
                )
            }))
    }
}

pub fn user(id: i64) -> User {
    User {
        id,
        username: Username::parse("lucas").unwrap(),
        role: Role::Admin,
    }
}

struct Fixed;

impl Clock for Fixed {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
    }
}

#[derive(Default)]
struct Counting(Mutex<u8>);

impl TokenSource for Counting {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        let mut n = self.0.lock().unwrap();
        *n += 1;
        Ok(SessionToken::from_bytes([*n; 32]))
    }
}

pub fn state() -> ApiTokensState {
    let store = Arc::new(Tokens::default());
    ApiTokensState {
        list: ListApiTokens::new(store.clone()),
        create: CreateApiToken::new(store.clone(), Arc::new(Counting::default()), Arc::new(Fixed)),
        revoke: RevokeApiToken::new(store.clone()),
        set_options: SetApiTokenOptions::new(store.clone()),
        authenticate: AuthenticateApiToken::new(store, Arc::new(Fixed)),
    }
}
