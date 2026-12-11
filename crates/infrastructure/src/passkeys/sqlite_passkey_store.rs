//! Passkeys in SQLite.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::{Role, User, Username};
use lar_domain::passkeys::{NewPasskey, Passkey, PasskeyStore};
use sqlx::SqlitePool;

/// Rows of `passkeys_credentials`.
#[derive(Debug, Clone)]
pub struct SqlitePasskeyStore {
    pool: SqlitePool,
}

impl SqlitePasskeyStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    user_id: i64,
    credential_id: Vec<u8>,
    public_key: Vec<u8>,
    sign_count: i64,
    rp_id: String,
    name: String,
    backed_up: bool,
    created_at: i64,
    last_used_at: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct Owned {
    #[sqlx(flatten)]
    row: Row,
    username: String,
    role: String,
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

fn unix(time: SystemTime) -> i64 {
    i64::try_from(time.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()).unwrap_or(i64::MAX)
}

fn time(secs: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).unwrap_or(0))
}

impl From<Row> for Passkey {
    fn from(r: Row) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            credential_id: r.credential_id,
            public_key: r.public_key,
            sign_count: u32::try_from(r.sign_count).unwrap_or(u32::MAX),
            rp_id: r.rp_id,
            name: r.name,
            backed_up: r.backed_up,
            created_at: time(r.created_at),
            last_used_at: r.last_used_at.map(time),
        }
    }
}

#[async_trait]
impl PasskeyStore for SqlitePasskeyStore {
    async fn list(&self, user_id: i64) -> Result<Vec<Passkey>, DomainError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT p.id, p.user_id, p.credential_id, p.public_key, p.sign_count, p.rp_id, p.name, \
             p.backed_up, p.created_at, p.last_used_at FROM passkeys_credentials p \
             WHERE p.user_id = ? ORDER BY p.id",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        Ok(rows.into_iter().map(Passkey::from).collect())
    }

    async fn add(&self, new: &NewPasskey, now: SystemTime) -> Result<Passkey, DomainError> {
        let done = sqlx::query(
            "INSERT INTO passkeys_credentials \
             (user_id, credential_id, public_key, sign_count, rp_id, name, backed_up, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (credential_id) DO NOTHING",
        )
        .bind(new.user_id)
        .bind(&new.credential_id)
        .bind(&new.public_key)
        .bind(i64::from(new.sign_count))
        .bind(&new.rp_id)
        .bind(&new.name)
        .bind(new.backed_up)
        .bind(unix(now))
        .execute(&self.pool)
        .await
        .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(DomainError::conflict(
                "passkeys_exists",
                "this passkey is already registered",
            ));
        }
        let id = done.last_insert_rowid();
        Ok(Passkey {
            id,
            user_id: new.user_id,
            credential_id: new.credential_id.clone(),
            public_key: new.public_key.clone(),
            sign_count: new.sign_count,
            rp_id: new.rp_id.clone(),
            name: new.name.clone(),
            backed_up: new.backed_up,
            created_at: time(unix(now)),
            last_used_at: None,
        })
    }

    async fn find(&self, credential_id: &[u8]) -> Result<Option<(Passkey, User)>, DomainError> {
        let row: Option<Owned> = sqlx::query_as(
            "SELECT p.id, p.user_id, p.credential_id, p.public_key, p.sign_count, p.rp_id, p.name, \
             p.backed_up, p.created_at, p.last_used_at, u.username, u.role \
             FROM passkeys_credentials p JOIN auth_users u ON u.id = p.user_id \
             WHERE p.credential_id = ?",
        )
        .bind(credential_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        let Some(owned) = row else { return Ok(None) };
        let stored = |e| DomainError::external("stored account", e);
        let user = User {
            id: owned.row.user_id,
            username: Username::parse(&owned.username).map_err(stored)?,
            role: Role::parse(&owned.role).map_err(stored)?,
        };
        Ok(Some((owned.row.into(), user)))
    }

    async fn record_use(&self, id: i64, sign_count: u32, now: SystemTime) -> Result<(), DomainError> {
        sqlx::query("UPDATE passkeys_credentials SET sign_count = ?, last_used_at = ? WHERE id = ?")
            .bind(i64::from(sign_count))
            .bind(unix(now))
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn delete(&self, user_id: i64, id: i64) -> Result<bool, DomainError> {
        let done = sqlx::query("DELETE FROM passkeys_credentials WHERE id = ? AND user_id = ?")
            .bind(id)
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(done.rows_affected() == 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn new(credential: &[u8]) -> NewPasskey {
        NewPasskey {
            user_id: 1,
            credential_id: credential.to_vec(),
            public_key: b"cose".to_vec(),
            sign_count: 0,
            rp_id: "lar.local".into(),
            name: "Safari on iPhone".into(),
            backed_up: true,
        }
    }

    #[tokio::test]
    async fn adds_finds_uses_and_deletes() {
        let pool = db::memory().await.unwrap();
        sqlx::query(
            "INSERT INTO auth_users (id, username, password_hash, created_at) VALUES (1, 'lucas', 'x', 0)",
        )
        .execute(&pool)
        .await
        .unwrap();
        let store = SqlitePasskeyStore::new(pool);
        let now = UNIX_EPOCH + Duration::from_secs(1000);
        let added = store.add(&new(b"c1"), now).await.unwrap();
        let err = store.add(&new(b"c1"), now).await.unwrap_err();
        assert_eq!(err.code(), Some("passkeys_exists"));
        let (found, user) = store.find(b"c1").await.unwrap().unwrap();
        assert_eq!(
            (found.id, user.username.as_str(), user.role),
            (added.id, "lucas", Role::Admin)
        );
        assert!(found.backed_up);
        store.record_use(added.id, 5, now).await.unwrap();
        let listed = store.list(1).await.unwrap();
        assert_eq!((listed[0].sign_count, listed[0].last_used_at), (5, Some(now)));
        assert!(!store.delete(2, added.id).await.unwrap());
        assert!(store.delete(1, added.id).await.unwrap());
        assert!(store.find(b"c1").await.unwrap().is_none());
    }
}
