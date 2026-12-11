//! In-memory ports shared by the account use-case tests.
#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::account::{
    AccountStore, Avatar, DisplayName, Profile, SessionClient, SessionDirectory, SessionInfo,
};
use lar_domain::auth::{SessionToken, Username};

use super::ChangePassword;
use crate::auth::fakes::{FakeClock, PlainHasher};

/// One account (id 1, password "old-password").
#[derive(Debug)]
pub struct MemoryAccount {
    name: Mutex<Option<DisplayName>>,
    avatar: Mutex<Option<Avatar>>,
    hash: Mutex<String>,
}

impl Default for MemoryAccount {
    fn default() -> Self {
        Self {
            name: Mutex::default(),
            avatar: Mutex::default(),
            hash: Mutex::new("hashed:old-password".into()),
        }
    }
}

#[async_trait]
impl AccountStore for MemoryAccount {
    async fn profile(&self, user_id: i64) -> Result<Profile, DomainError> {
        Ok(Profile {
            user_id,
            username: Username::parse("lucas").unwrap(),
            display_name: self.name.lock().unwrap().clone(),
            avatar_updated_at: self
                .avatar
                .lock()
                .unwrap()
                .as_ref()
                .map(|_| SystemTime::UNIX_EPOCH),
            created_at: SystemTime::UNIX_EPOCH,
        })
    }
    async fn set_display_name(&self, _: i64, name: Option<&DisplayName>) -> Result<(), DomainError> {
        *self.name.lock().unwrap() = name.cloned();
        Ok(())
    }
    async fn set_avatar(&self, _: i64, avatar: Option<&Avatar>) -> Result<(), DomainError> {
        *self.avatar.lock().unwrap() = avatar.cloned();
        Ok(())
    }
    async fn avatar(&self, _: i64) -> Result<Option<Avatar>, DomainError> {
        Ok(self.avatar.lock().unwrap().clone())
    }
    async fn password_hash(&self, _: i64) -> Result<String, DomainError> {
        Ok(self.hash.lock().unwrap().clone())
    }
    async fn set_password_hash(&self, _: i64, hash: &str) -> Result<(), DomainError> {
        hash.clone_into(&mut self.hash.lock().unwrap());
        Ok(())
    }
}

/// Open sessions as (user, id, token), plus a count of touches.
#[derive(Debug, Default)]
pub struct MemoryDirectory {
    open: Mutex<Vec<(i64, i64, SessionToken)>>,
    touches: Mutex<usize>,
}

impl MemoryDirectory {
    pub fn is_open(&self, token: &SessionToken) -> bool {
        self.open.lock().unwrap().iter().any(|(_, _, t)| t == token)
    }
    pub fn touches(&self) -> usize {
        *self.touches.lock().unwrap()
    }
}

#[async_trait]
impl SessionDirectory for MemoryDirectory {
    async fn touch(&self, _: &SessionToken, _: &SessionClient, _: SystemTime) -> Result<(), DomainError> {
        *self.touches.lock().unwrap() += 1;
        Ok(())
    }
    async fn list(
        &self,
        user_id: i64,
        current: &SessionToken,
        now: SystemTime,
    ) -> Result<Vec<SessionInfo>, DomainError> {
        let open = self.open.lock().unwrap();
        Ok(open
            .iter()
            .filter(|(u, _, _)| *u == user_id)
            .map(|(_, id, t)| SessionInfo {
                id: *id,
                created_at: now,
                last_seen_at: now,
                expires_at: now,
                client: SessionClient::default(),
                current: t == current,
            })
            .collect())
    }
    async fn revoke(&self, user_id: i64, id: i64) -> Result<(), DomainError> {
        let mut open = self.open.lock().unwrap();
        let before = open.len();
        open.retain(|(u, i, _)| !(*u == user_id && *i == id));
        if open.len() == before {
            return Err(DomainError::NotFound("session".into()));
        }
        Ok(())
    }
    async fn revoke_others(&self, user_id: i64, keep: &SessionToken) -> Result<u64, DomainError> {
        let mut open = self.open.lock().unwrap();
        let before = open.len();
        open.retain(|(u, _, t)| *u != user_id || t == keep);
        Ok((before - open.len()) as u64)
    }
}

#[derive(Debug, Default)]
pub struct AccountFakes {
    pub store: Arc<MemoryAccount>,
    pub sessions: Arc<MemoryDirectory>,
    pub clock: Arc<FakeClock>,
}

impl AccountFakes {
    /// Opens session `id` for `user_id`; its token bytes are all `id`.
    pub fn open_session(&self, user_id: i64, id: u8) -> SessionToken {
        let token = SessionToken::from_bytes([id; 32]);
        let mut open = self.sessions.open.lock().unwrap();
        if !open.iter().any(|(_, _, t)| t == &token) {
            open.push((user_id, i64::from(id), token.clone()));
        }
        token
    }

    pub fn change_password(&self) -> ChangePassword {
        ChangePassword::new(self.store.clone(), Arc::new(PlainHasher), self.sessions.clone())
    }
}
