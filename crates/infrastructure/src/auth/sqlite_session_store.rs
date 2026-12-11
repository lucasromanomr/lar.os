use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::{Role, SessionStore, SessionToken, User, Username};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;

/// Sessions in the `auth_sessions` table, keyed by the SHA-256 of the token.
#[derive(Debug, Clone)]
pub struct SqliteSessionStore {
    pool: SqlitePool,
}

impl SqliteSessionStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

/// The SHA-256 of a token: the only form sessions are stored in.
pub(crate) fn token_hash(token: &SessionToken) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// Unix seconds; times before 1970 read as 0.
pub(crate) fn unix(t: SystemTime) -> i64 {
    let secs = t
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs();
    i64::try_from(secs).unwrap_or(i64::MAX)
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl SessionStore for SqliteSessionStore {
    async fn create(
        &self,
        token: &SessionToken,
        user_id: i64,
        now: SystemTime,
        expires_at: SystemTime,
    ) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        sqlx::query("DELETE FROM auth_sessions WHERE expires_at <= ?")
            .bind(unix(now))
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        sqlx::query(
            "INSERT INTO auth_sessions (token_hash, user_id, created_at, expires_at)
             VALUES (?, ?, ?, ?)",
        )
        .bind(token_hash(token))
        .bind(user_id)
        .bind(unix(now))
        .bind(unix(expires_at))
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)
    }

    async fn find_user(&self, token: &SessionToken, now: SystemTime) -> Result<Option<User>, DomainError> {
        let row: Option<(i64, String, String)> = sqlx::query_as(
            "SELECT u.id, u.username, u.role FROM auth_sessions s
             JOIN auth_users u ON u.id = s.user_id
             WHERE s.token_hash = ? AND s.expires_at > ?",
        )
        .bind(token_hash(token))
        .bind(unix(now))
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        row.map(|(id, username, role)| {
            let username =
                Username::parse(&username).map_err(|e| DomainError::external("stored username", e))?;
            let role = Role::parse(&role).map_err(|e| DomainError::external("stored role", e))?;
            Ok(User { id, username, role })
        })
        .transpose()
    }

    async fn delete(&self, token: &SessionToken) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM auth_sessions WHERE token_hash = ?")
            .bind(token_hash(token))
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::auth::UserRepository;

    use super::*;
    use crate::auth::SqliteUserRepository;

    const DAY: Duration = Duration::from_secs(86_400);

    async fn setup() -> (SqlitePool, SqliteSessionStore, User) {
        let pool = crate::db::memory().await.unwrap();
        let user = SqliteUserRepository::new(pool.clone())
            .create_first(&Username::parse("lucas").unwrap(), "h")
            .await
            .unwrap();
        (pool.clone(), SqliteSessionStore::new(pool), user)
    }

    #[tokio::test]
    async fn create_find_delete() {
        let (_, store, user) = setup().await;
        let now = SystemTime::now();
        let token = SessionToken::from_bytes([1; 32]);
        store.create(&token, user.id, now, now + DAY).await.unwrap();
        assert_eq!(store.find_user(&token, now).await.unwrap(), Some(user));
        let other = SessionToken::from_bytes([2; 32]);
        assert_eq!(store.find_user(&other, now).await.unwrap(), None);
        store.delete(&token).await.unwrap();
        assert_eq!(store.find_user(&token, now).await.unwrap(), None);
    }

    #[tokio::test]
    async fn stores_only_the_hash() {
        let (pool, store, user) = setup().await;
        let now = SystemTime::now();
        let token = SessionToken::from_bytes([3; 32]);
        store.create(&token, user.id, now, now + DAY).await.unwrap();
        let stored: Vec<u8> = sqlx::query_scalar("SELECT token_hash FROM auth_sessions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_ne!(stored, token.as_bytes().to_vec());
        assert_eq!(stored, token_hash(&token));
    }

    #[tokio::test]
    async fn expired_sessions_are_rejected_and_pruned() {
        let (pool, store, user) = setup().await;
        let now = SystemTime::now();
        let old = SessionToken::from_bytes([4; 32]);
        store.create(&old, user.id, now, now + DAY).await.unwrap();
        let later = now + 2 * DAY;
        assert_eq!(store.find_user(&old, later).await.unwrap(), None);

        let fresh = SessionToken::from_bytes([5; 32]);
        store.create(&fresh, user.id, later, later + DAY).await.unwrap();
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM auth_sessions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
    }
}
