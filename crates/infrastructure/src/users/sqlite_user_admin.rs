use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::account::{DisplayName, Profile};
use lar_domain::auth::{Role, User, Username};
use lar_domain::users::{UserAdmin, UserEntry};
use sqlx::SqlitePool;

/// Accounts in `auth_users`, with their `account_profiles` row for the list.
#[derive(Debug, Clone)]
pub struct SqliteUserAdmin {
    pool: SqlitePool,
}

impl SqliteUserAdmin {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    username: String,
    role: String,
    created_at: i64,
    display_name: Option<String>,
    avatar_updated_at: Option<i64>,
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

fn stored(e: DomainError) -> DomainError {
    DomainError::external("stored account", e)
}

fn time(secs: i64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).unwrap_or(0))
}

fn not_found() -> DomainError {
    DomainError::NotFound("user".into())
}

impl Row {
    fn into_entry(self) -> Result<UserEntry, DomainError> {
        Ok(UserEntry {
            role: Role::parse(&self.role).map_err(stored)?,
            profile: Profile {
                user_id: self.id,
                username: Username::parse(&self.username).map_err(stored)?,
                display_name: self
                    .display_name
                    .and_then(|n| DisplayName::parse_optional(&n).ok().flatten()),
                avatar_updated_at: self.avatar_updated_at.map(time),
                created_at: time(self.created_at),
            },
        })
    }
}

impl SqliteUserAdmin {
    async fn exists(&self, id: i64) -> Result<bool, DomainError> {
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM auth_users WHERE id = ?)")
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .map_err(db)
    }

    /// `true` when the guarded statement changed a row; `NotFound` when there is no such user.
    async fn guarded(&self, changed: u64, id: i64) -> Result<bool, DomainError> {
        if changed > 0 {
            return Ok(true);
        }
        if self.exists(id).await? {
            Ok(false)
        } else {
            Err(not_found())
        }
    }
}

#[async_trait]
impl UserAdmin for SqliteUserAdmin {
    async fn list(&self) -> Result<Vec<UserEntry>, DomainError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT u.id, u.username, u.role, u.created_at, p.display_name, p.avatar_updated_at
             FROM auth_users u LEFT JOIN account_profiles p ON p.user_id = u.id
             ORDER BY u.id",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        rows.into_iter().map(Row::into_entry).collect()
    }

    async fn find(&self, id: i64) -> Result<Option<User>, DomainError> {
        let row: Option<(String, String)> =
            sqlx::query_as("SELECT username, role FROM auth_users WHERE id = ?")
                .bind(id)
                .fetch_optional(&self.pool)
                .await
                .map_err(db)?;
        row.map(|(username, role)| {
            Ok(User {
                id,
                username: Username::parse(&username).map_err(stored)?,
                role: Role::parse(&role).map_err(stored)?,
            })
        })
        .transpose()
    }

    async fn create(
        &self,
        username: &Username,
        password_hash: &str,
        role: Role,
    ) -> Result<User, DomainError> {
        let id: Option<i64> = sqlx::query_scalar(
            "INSERT INTO auth_users (username, password_hash, role) VALUES (?, ?, ?)
             ON CONFLICT (username) DO NOTHING RETURNING id",
        )
        .bind(username.as_str())
        .bind(password_hash)
        .bind(role.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        let id = id.ok_or_else(|| {
            DomainError::conflict("users_name_taken", "that user name is in use").with("name", username)
        })?;
        Ok(User {
            id,
            username: username.clone(),
            role,
        })
    }

    async fn set_role(&self, id: i64, role: Role) -> Result<bool, DomainError> {
        // The guard is part of the same statement, so two administrators demoting each
        // other at once cannot both succeed.
        let done = sqlx::query(
            "UPDATE auth_users SET role = ?1 WHERE id = ?2 AND (?1 = 'admin' OR role != 'admin'
                 OR (SELECT COUNT(*) FROM auth_users WHERE role = 'admin') > 1)",
        )
        .bind(role.as_str())
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        self.guarded(done.rows_affected(), id).await
    }

    async fn reset_password(&self, id: i64, password_hash: &str) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        let done = sqlx::query("UPDATE auth_users SET password_hash = ? WHERE id = ?")
            .bind(password_hash)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(not_found());
        }
        sqlx::query("DELETE FROM auth_sessions WHERE user_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        tx.commit().await.map_err(db)
    }

    async fn delete(&self, id: i64) -> Result<bool, DomainError> {
        let done = sqlx::query(
            "DELETE FROM auth_users WHERE id = ? AND (role != 'admin'
                 OR (SELECT COUNT(*) FROM auth_users WHERE role = 'admin') > 1)",
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        self.guarded(done.rows_affected(), id).await
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use lar_domain::auth::{SessionStore, SessionToken, UserRepository};

    use super::*;
    use crate::auth::{SqliteSessionStore, SqliteUserRepository};

    fn name(s: &str) -> Username {
        Username::parse(s).unwrap()
    }

    async fn setup() -> (SqlitePool, SqliteUserAdmin, User) {
        let pool = crate::db::memory().await.unwrap();
        let first = SqliteUserRepository::new(pool.clone())
            .create_first(&name("lucas"), "h")
            .await
            .unwrap();
        (pool.clone(), SqliteUserAdmin::new(pool), first)
    }

    #[tokio::test]
    async fn the_first_account_is_an_admin_and_others_join() {
        let (_, admin, first) = setup().await;
        assert_eq!(first.role, Role::Admin);
        let ana = admin.create(&name("ana"), "h2", Role::Member).await.unwrap();
        let taken = admin.create(&name("ana"), "h3", Role::Admin).await.unwrap_err();
        assert_eq!(taken.code(), Some("users_name_taken"));
        let list = admin.list().await.unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[1].profile.username.as_str(), "ana");
        assert_eq!(list[1].role, Role::Member);
        assert_eq!(admin.find(ana.id).await.unwrap(), Some(ana));
    }

    #[tokio::test]
    async fn never_leaves_the_server_without_an_admin() {
        let (_, admin, first) = setup().await;
        assert!(!admin.set_role(first.id, Role::Member).await.unwrap());
        assert!(!admin.delete(first.id).await.unwrap());
        let ana = admin.create(&name("ana"), "h2", Role::Admin).await.unwrap();
        assert!(admin.set_role(first.id, Role::Member).await.unwrap());
        assert!(!admin.set_role(ana.id, Role::Member).await.unwrap());
        assert!(admin.delete(first.id).await.unwrap());
        assert!(matches!(
            admin.delete(first.id).await,
            Err(DomainError::NotFound(_))
        ));
        assert!(matches!(
            admin.set_role(77, Role::Admin).await,
            Err(DomainError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn reset_password_ends_that_users_sessions() {
        let (pool, admin, _) = setup().await;
        let ana = admin.create(&name("ana"), "h2", Role::Member).await.unwrap();
        let sessions = SqliteSessionStore::new(pool.clone());
        let now = SystemTime::now();
        let token = SessionToken::from_bytes([7; 32]);
        sessions
            .create(&token, ana.id, now, now + Duration::from_secs(60))
            .await
            .unwrap();
        admin.reset_password(ana.id, "h9").await.unwrap();
        assert!(sessions.find_user(&token, now).await.unwrap().is_none());
        let hash: String = sqlx::query_scalar("SELECT password_hash FROM auth_users WHERE id = ?")
            .bind(ana.id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(hash, "h9");
        assert!(matches!(
            admin.reset_password(77, "x").await,
            Err(DomainError::NotFound(_))
        ));
    }
}
