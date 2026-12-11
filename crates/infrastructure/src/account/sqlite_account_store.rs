use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::account::{AccountStore, Avatar, DisplayName, Profile};
use lar_domain::auth::Username;
use sqlx::SqlitePool;

/// Profiles in `account_profiles`; the password hash stays in `auth_users`.
#[derive(Debug, Clone)]
pub struct SqliteAccountStore {
    pool: SqlitePool,
}

impl SqliteAccountStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct ProfileRow {
    username: String,
    created_at: i64,
    display_name: Option<String>,
    avatar_updated_at: Option<i64>,
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

fn time(secs: i64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).unwrap_or(0))
}

fn gone() -> DomainError {
    DomainError::NotFound("account".into())
}

impl SqliteAccountStore {
    /// Makes sure the profile row exists, so updates can be plain `UPDATE`s.
    async fn ensure_row(&self, user_id: i64) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT OR IGNORE INTO account_profiles (user_id)
             SELECT id FROM auth_users WHERE id = ?",
        )
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }
}

#[async_trait]
impl AccountStore for SqliteAccountStore {
    async fn profile(&self, user_id: i64) -> Result<Profile, DomainError> {
        let row: ProfileRow = sqlx::query_as(
            "SELECT u.username, u.created_at, p.display_name, p.avatar_updated_at
             FROM auth_users u LEFT JOIN account_profiles p ON p.user_id = u.id
             WHERE u.id = ?",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?
        .ok_or_else(gone)?;
        let stored = |e| DomainError::external("stored account", e);
        Ok(Profile {
            user_id,
            username: Username::parse(&row.username).map_err(stored)?,
            // A name stored by an older rule still shows; a broken one reads as none.
            display_name: row
                .display_name
                .and_then(|n| DisplayName::parse_optional(&n).ok().flatten()),
            avatar_updated_at: row.avatar_updated_at.map(time),
            created_at: time(row.created_at),
        })
    }

    async fn set_display_name(&self, user_id: i64, name: Option<&DisplayName>) -> Result<(), DomainError> {
        self.ensure_row(user_id).await?;
        sqlx::query("UPDATE account_profiles SET display_name = ? WHERE user_id = ?")
            .bind(name.map(DisplayName::as_str))
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn set_avatar(&self, user_id: i64, avatar: Option<&Avatar>) -> Result<(), DomainError> {
        self.ensure_row(user_id).await?;
        sqlx::query(
            "UPDATE account_profiles SET avatar = ?, avatar_kind = ?,
                 avatar_updated_at = CASE WHEN ? IS NULL THEN NULL ELSE unixepoch() END
             WHERE user_id = ?",
        )
        .bind(avatar.map(Avatar::bytes))
        .bind(avatar.map(|a| a.kind().mime()))
        .bind(avatar.map(|_| 1))
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn avatar(&self, user_id: i64) -> Result<Option<Avatar>, DomainError> {
        let bytes: Option<Option<Vec<u8>>> =
            sqlx::query_scalar("SELECT avatar FROM account_profiles WHERE user_id = ?")
                .bind(user_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(db)?;
        // Parsed again on the way out, so a stored file is served only as what it really is.
        bytes
            .flatten()
            .map(|b| Avatar::parse(b).map_err(|e| DomainError::external("stored avatar", e)))
            .transpose()
    }

    async fn password_hash(&self, user_id: i64) -> Result<String, DomainError> {
        sqlx::query_scalar("SELECT password_hash FROM auth_users WHERE id = ?")
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?
            .ok_or_else(gone)
    }

    async fn set_password_hash(&self, user_id: i64, hash: &str) -> Result<(), DomainError> {
        let done = sqlx::query("UPDATE auth_users SET password_hash = ? WHERE id = ?")
            .bind(hash)
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(gone());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use lar_domain::auth::UserRepository;

    use super::*;
    use crate::auth::SqliteUserRepository;

    async fn setup() -> (SqliteAccountStore, i64) {
        let pool = crate::db::memory().await.unwrap();
        let user = SqliteUserRepository::new(pool.clone())
            .create_first(&Username::parse("lucas").unwrap(), "h1")
            .await
            .unwrap();
        (SqliteAccountStore::new(pool), user.id)
    }

    #[tokio::test]
    async fn profile_starts_empty_and_keeps_changes() {
        let (store, id) = setup().await;
        let profile = store.profile(id).await.unwrap();
        assert_eq!(profile.username.as_str(), "lucas");
        assert_eq!(profile.display_name, None);
        assert_eq!(profile.avatar_updated_at, None);

        let name = DisplayName::parse_optional("Lucas Romano").unwrap();
        store.set_display_name(id, name.as_ref()).await.unwrap();
        assert_eq!(store.profile(id).await.unwrap().display_name, name);
        store.set_display_name(id, None).await.unwrap();
        assert_eq!(store.profile(id).await.unwrap().display_name, None);
    }

    #[tokio::test]
    async fn avatar_round_trip() {
        let (store, id) = setup().await;
        assert_eq!(store.avatar(id).await.unwrap(), None);
        let avatar = Avatar::parse(b"\x89PNG\r\n\x1a\npixels".to_vec()).unwrap();
        store.set_avatar(id, Some(&avatar)).await.unwrap();
        assert_eq!(store.avatar(id).await.unwrap(), Some(avatar));
        assert!(store.profile(id).await.unwrap().avatar_updated_at.is_some());
        store.set_avatar(id, None).await.unwrap();
        assert_eq!(store.avatar(id).await.unwrap(), None);
        assert!(store.profile(id).await.unwrap().avatar_updated_at.is_none());
    }

    #[tokio::test]
    async fn password_hash_changes_in_auth_users() {
        let (store, id) = setup().await;
        assert_eq!(store.password_hash(id).await.unwrap(), "h1");
        store.set_password_hash(id, "h2").await.unwrap();
        assert_eq!(store.password_hash(id).await.unwrap(), "h2");
        assert!(matches!(store.profile(99).await, Err(DomainError::NotFound(_))));
        assert!(matches!(
            store.set_password_hash(99, "x").await,
            Err(DomainError::NotFound(_))
        ));
    }
}
