//! In-memory ports shared by the migration use-case tests.
#![allow(clippy::unwrap_used)]

use std::sync::Mutex;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::{Credentials, User, UserRepository, Username};
use lar_domain::migration::{MigrationSource, Snapshot, SourceAccount, SourceKind};

pub struct FixedSource(pub Snapshot);

#[async_trait]
impl MigrationSource for FixedSource {
    fn kind(&self) -> SourceKind {
        SourceKind::Homeio
    }
    async fn read(&self) -> Result<Snapshot, DomainError> {
        Ok(self.0.clone())
    }
}

pub fn snapshot_with(username: &str) -> Snapshot {
    Snapshot {
        accounts: vec![SourceAccount {
            username: username.into(),
            password_hash: Some("$scrypt$ln=14,r=8,p=1$c2FsdA$aGFzaA".into()),
            two_factor: false,
        }],
        ..Snapshot::default()
    }
}

#[derive(Debug, Default)]
pub struct MemoryUsers(pub Mutex<Vec<Credentials>>);

#[async_trait]
impl UserRepository for MemoryUsers {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(!self.0.lock().unwrap().is_empty())
    }
    async fn create_first(&self, username: &Username, password_hash: &str) -> Result<User, DomainError> {
        let mut users = self.0.lock().unwrap();
        if !users.is_empty() {
            return Err(DomainError::Conflict("an account already exists".into()));
        }
        let user = User {
            id: 1,
            username: username.clone(),
        };
        users.push(Credentials {
            user: user.clone(),
            password_hash: password_hash.into(),
        });
        Ok(user)
    }
    async fn find_credentials(&self, username: &Username) -> Result<Option<Credentials>, DomainError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|c| &c.user.username == username)
            .cloned())
    }
}
