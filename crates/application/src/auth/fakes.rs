//! In-memory ports shared by the auth use-case tests.
#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionReach, SessionStore, SessionToken, TokenSource,
    User, UserRepository, Username,
};

use super::{Authenticate, GetAuthStatus, Login, SetupAdmin, start_session};

#[derive(Debug, Default)]
pub struct FakeClock(Mutex<Duration>);

impl FakeClock {
    pub fn advance(&self, by: Duration) {
        *self.0.lock().unwrap() += by;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000) + *self.0.lock().unwrap()
    }
}

#[derive(Debug, Default)]
pub struct CountingTokens(Mutex<u8>);

impl TokenSource for CountingTokens {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        let mut n = self.0.lock().unwrap();
        *n += 1;
        Ok(SessionToken::from_bytes([*n; 32]))
    }
}

/// A password drawn for each run, so no test carries a fixed one.
pub fn random_password() -> String {
    use std::hash::{BuildHasher, RandomState};
    format!("pw-{:016x}", RandomState::new().hash_one(0))
}

/// "Hashes" by prefixing; good enough to check the use cases call it right.
#[derive(Debug)]
pub struct PlainHasher;

#[async_trait]
impl PasswordHasher for PlainHasher {
    async fn hash(&self, password: &Password) -> Result<String, DomainError> {
        Ok(format!("hashed:{}", password.as_str()))
    }
    async fn verify(&self, password: &str, hash: Option<&str>) -> Result<bool, DomainError> {
        Ok(hash == Some(format!("hashed:{password}").as_str()))
    }
}

#[derive(Debug, Default)]
pub struct MemoryUsers(pub(crate) Mutex<Vec<Credentials>>);

#[async_trait]
impl UserRepository for MemoryUsers {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(!self.0.lock().unwrap().is_empty())
    }
    async fn create_first(&self, username: &Username, hash: &str) -> Result<User, DomainError> {
        let mut users = self.0.lock().unwrap();
        if !users.is_empty() {
            return Err(DomainError::Conflict("exists".into()));
        }
        let user = User {
            id: 1,
            username: username.clone(),
            role: lar_domain::auth::Role::Admin,
        };
        users.push(Credentials {
            user: user.clone(),
            password_hash: hash.to_owned(),
        });
        Ok(user)
    }
    async fn find_credentials(&self, username: &Username) -> Result<Option<Credentials>, DomainError> {
        let users = self.0.lock().unwrap();
        Ok(users.iter().find(|c| &c.user.username == username).cloned())
    }
}

#[derive(Debug)]
struct Row {
    token: SessionToken,
    user: User,
    expires_at: SystemTime,
}

#[derive(Debug)]
pub struct MemorySessions {
    users: Arc<MemoryUsers>,
    rows: Mutex<Vec<Row>>,
}

#[async_trait]
impl SessionStore for MemorySessions {
    async fn create(
        &self,
        token: &SessionToken,
        user_id: i64,
        now: SystemTime,
        expires_at: SystemTime,
    ) -> Result<(), DomainError> {
        let user = self
            .users
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|c| c.user.id == user_id)
            .map(|c| c.user.clone())
            .unwrap();
        let mut rows = self.rows.lock().unwrap();
        rows.retain(|r| r.expires_at > now);
        rows.push(Row {
            token: token.clone(),
            user,
            expires_at,
        });
        Ok(())
    }
    async fn find_user(&self, token: &SessionToken, now: SystemTime) -> Result<Option<User>, DomainError> {
        let rows = self.rows.lock().unwrap();
        Ok(rows
            .iter()
            .find(|r| &r.token == token && r.expires_at > now)
            .map(|r| r.user.clone()))
    }
    async fn delete(&self, token: &SessionToken) -> Result<(), DomainError> {
        self.rows.lock().unwrap().retain(|r| &r.token != token);
        Ok(())
    }
}

#[derive(Debug)]
pub struct Fakes {
    pub users: Arc<MemoryUsers>,
    pub sessions: Arc<MemorySessions>,
    pub clock: Arc<FakeClock>,
    pub tokens: Arc<CountingTokens>,
}

impl Default for Fakes {
    fn default() -> Self {
        let users = Arc::new(MemoryUsers::default());
        Self {
            sessions: Arc::new(MemorySessions {
                users: users.clone(),
                rows: Mutex::default(),
            }),
            users,
            clock: Arc::default(),
            tokens: Arc::default(),
        }
    }
}

impl Fakes {
    pub async fn with_user(name: &str, password: &str) -> Self {
        let f = Self::default();
        f.setup().execute(name, password).await.unwrap();
        f
    }

    pub async fn session_for_first_user(&self) -> SessionToken {
        let user = self.users.0.lock().unwrap()[0].user.clone();
        start_session(
            &*self.sessions,
            &*self.clock,
            &*self.tokens,
            user,
            SessionReach::Home,
        )
        .await
        .unwrap()
        .token
    }

    pub fn authenticate(&self) -> Authenticate {
        Authenticate::new(self.sessions.clone(), self.clock.clone())
    }

    pub fn status(&self) -> GetAuthStatus {
        GetAuthStatus::new(self.users.clone(), self.authenticate())
    }

    pub fn setup(&self) -> SetupAdmin {
        SetupAdmin::new(
            self.users.clone(),
            Arc::new(PlainHasher),
            self.sessions.clone(),
            self.clock.clone(),
            self.tokens.clone(),
        )
    }

    pub fn login(&self) -> Login {
        Login::new(
            self.users.clone(),
            Arc::new(PlainHasher),
            self.sessions.clone(),
            self.clock.clone(),
            self.tokens.clone(),
        )
    }
}
