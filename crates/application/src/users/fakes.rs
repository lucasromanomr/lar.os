//! An in-memory account list shared by the users use-case tests.
#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::account::Profile;
use lar_domain::auth::{Role, User, Username};
use lar_domain::users::{UserAdmin, UserEntry};

use super::CreateUser;
use crate::auth::fakes::PlainHasher;

#[derive(Debug, Default)]
pub struct MemoryUsers(Mutex<Vec<(User, String)>>);

impl MemoryUsers {
    pub fn hash_of(&self, id: i64) -> Option<String> {
        let rows = self.0.lock().unwrap();
        rows.iter().find(|(u, _)| u.id == id).map(|(_, h)| h.clone())
    }

    fn admins(rows: &[(User, String)]) -> usize {
        rows.iter().filter(|(u, _)| u.role.is_admin()).count()
    }
}

#[async_trait]
impl UserAdmin for MemoryUsers {
    async fn list(&self) -> Result<Vec<UserEntry>, DomainError> {
        let rows = self.0.lock().unwrap();
        Ok(rows
            .iter()
            .map(|(u, _)| UserEntry {
                profile: Profile {
                    user_id: u.id,
                    username: u.username.clone(),
                    display_name: None,
                    avatar_updated_at: None,
                    created_at: SystemTime::UNIX_EPOCH,
                },
                role: u.role,
            })
            .collect())
    }
    async fn find(&self, id: i64) -> Result<Option<User>, DomainError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|(u, _)| u.id == id)
            .map(|(u, _)| u.clone()))
    }
    async fn create(&self, username: &Username, hash: &str, role: Role) -> Result<User, DomainError> {
        let mut rows = self.0.lock().unwrap();
        if rows.iter().any(|(u, _)| &u.username == username) {
            return Err(DomainError::conflict("users_name_taken", "taken"));
        }
        let id = rows.iter().map(|(u, _)| u.id).max().unwrap_or(0) + 1;
        let user = User {
            id,
            username: username.clone(),
            role,
        };
        rows.push((user.clone(), hash.to_owned()));
        Ok(user)
    }
    async fn set_role(&self, id: i64, role: Role) -> Result<bool, DomainError> {
        let mut rows = self.0.lock().unwrap();
        let admins = Self::admins(&rows);
        let row = rows
            .iter_mut()
            .find(|(u, _)| u.id == id)
            .ok_or_else(|| DomainError::NotFound("user".into()))?;
        if row.0.role.is_admin() && !role.is_admin() && admins == 1 {
            return Ok(false);
        }
        row.0.role = role;
        Ok(true)
    }
    async fn reset_password(&self, id: i64, hash: &str) -> Result<(), DomainError> {
        let mut rows = self.0.lock().unwrap();
        let row = rows
            .iter_mut()
            .find(|(u, _)| u.id == id)
            .ok_or_else(|| DomainError::NotFound("user".into()))?;
        hash.clone_into(&mut row.1);
        Ok(())
    }
    async fn delete(&self, id: i64) -> Result<bool, DomainError> {
        let mut rows = self.0.lock().unwrap();
        let admins = Self::admins(&rows);
        let Some(at) = rows.iter().position(|(u, _)| u.id == id) else {
            return Err(DomainError::NotFound("user".into()));
        };
        if rows[at].0.role.is_admin() && admins == 1 {
            return Ok(false);
        }
        rows.remove(at);
        Ok(true)
    }
}

#[derive(Debug)]
pub struct UsersFakes {
    pub users: Arc<MemoryUsers>,
    pub admin: User,
}

impl UsersFakes {
    /// One administrator, `lucas` (id 1).
    pub fn with_admin() -> Self {
        let admin = User {
            id: 1,
            username: Username::parse("lucas").unwrap(),
            role: Role::Admin,
        };
        let users = Arc::new(MemoryUsers(Mutex::new(vec![(admin.clone(), "hashed:x".into())])));
        Self { users, admin }
    }

    pub fn hasher(&self) -> Arc<PlainHasher> {
        Arc::new(PlainHasher)
    }

    pub fn create(&self) -> CreateUser {
        CreateUser::new(self.users.clone(), self.hasher())
    }

    pub async fn add(&self, name: &str, role: Role) -> User {
        self.create().execute(name, "some-password", role).await.unwrap()
    }
}
