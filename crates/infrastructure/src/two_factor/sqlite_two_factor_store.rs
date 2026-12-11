//! Authenticator keys and recovery codes in SQLite.

use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::two_factor::{TotpRecord, TotpSecret, TwoFactorStore};
use sqlx::SqlitePool;

/// Rows of `two_factor_totp` and `two_factor_recovery_codes`.
#[derive(Debug, Clone)]
pub struct SqliteTwoFactorStore {
    pool: SqlitePool,
}

impl SqliteTwoFactorStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

fn now() -> i64 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    i64::try_from(secs).unwrap_or(i64::MAX)
}

fn step_value(step: u64) -> i64 {
    i64::try_from(step).unwrap_or(i64::MAX)
}

async fn insert_codes(
    tx: &mut sqlx::SqliteConnection,
    user_id: i64,
    hashes: &[String],
) -> Result<(), DomainError> {
    sqlx::query("DELETE FROM two_factor_recovery_codes WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    for hash in hashes {
        sqlx::query("INSERT INTO two_factor_recovery_codes (user_id, code_hash) VALUES (?, ?)")
            .bind(user_id)
            .bind(hash)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    Ok(())
}

#[async_trait]
impl TwoFactorStore for SqliteTwoFactorStore {
    async fn record(&self, user_id: i64) -> Result<Option<TotpRecord>, DomainError> {
        let row: Option<(String, Option<i64>)> =
            sqlx::query_as("SELECT secret, enabled_at FROM two_factor_totp WHERE user_id = ?")
                .bind(user_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(db)?;
        Ok(row.map(|(secret, enabled_at)| TotpRecord {
            secret: TotpSecret::new(secret),
            enabled: enabled_at.is_some(),
        }))
    }

    async fn save_pending(&self, user_id: i64, secret: &TotpSecret) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO two_factor_totp (user_id, secret) VALUES (?, ?) \
             ON CONFLICT (user_id) DO UPDATE SET secret = excluded.secret, last_step = NULL \
             WHERE two_factor_totp.enabled_at IS NULL",
        )
        .bind(user_id)
        .bind(secret.as_str())
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn enable(&self, user_id: i64, recovery_hashes: &[String]) -> Result<bool, DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        let done =
            sqlx::query("UPDATE two_factor_totp SET enabled_at = ? WHERE user_id = ? AND enabled_at IS NULL")
                .bind(now())
                .bind(user_id)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
        if done.rows_affected() == 0 {
            return Ok(false);
        }
        insert_codes(&mut tx, user_id, recovery_hashes).await?;
        tx.commit().await.map_err(db)?;
        Ok(true)
    }

    async fn accept_step(&self, user_id: i64, step: u64) -> Result<bool, DomainError> {
        // One statement, so two requests racing with the same code cannot both win.
        let done = sqlx::query(
            "UPDATE two_factor_totp SET last_step = ? \
             WHERE user_id = ? AND (last_step IS NULL OR last_step < ?)",
        )
        .bind(step_value(step))
        .bind(user_id)
        .bind(step_value(step))
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(done.rows_affected() == 1)
    }

    async fn use_recovery_code(&self, user_id: i64, hash: &str) -> Result<bool, DomainError> {
        let done = sqlx::query(
            "UPDATE two_factor_recovery_codes SET used_at = ? WHERE id = ( \
               SELECT id FROM two_factor_recovery_codes \
               WHERE user_id = ? AND code_hash = ? AND used_at IS NULL LIMIT 1)",
        )
        .bind(now())
        .bind(user_id)
        .bind(hash)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(done.rows_affected() == 1)
    }

    async fn replace_recovery_codes(&self, user_id: i64, hashes: &[String]) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        insert_codes(&mut tx, user_id, hashes).await?;
        tx.commit().await.map_err(db)
    }

    async fn recovery_codes_left(&self, user_id: i64) -> Result<u32, DomainError> {
        let (left,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM two_factor_recovery_codes WHERE user_id = ? AND used_at IS NULL",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(db)?;
        Ok(u32::try_from(left).unwrap_or(0))
    }

    async fn disable(&self, user_id: i64) -> Result<bool, DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        sqlx::query("DELETE FROM two_factor_recovery_codes WHERE user_id = ?")
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        let done = sqlx::query("DELETE FROM two_factor_totp WHERE user_id = ?")
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(done.rows_affected() == 1)
    }

    async fn enabled_users(&self) -> Result<Vec<i64>, DomainError> {
        let rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT user_id FROM two_factor_totp WHERE enabled_at IS NOT NULL ORDER BY user_id",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        Ok(rows.into_iter().map(|(id,)| id).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    async fn store_with_user() -> SqliteTwoFactorStore {
        let pool = db::memory().await.unwrap();
        sqlx::query(
            "INSERT INTO auth_users (id, username, password_hash, created_at) VALUES (1, 'lucas', 'x', 0)",
        )
        .execute(&pool)
        .await
        .unwrap();
        SqliteTwoFactorStore::new(pool)
    }

    #[tokio::test]
    async fn setup_enable_and_disable() {
        let store = store_with_user().await;
        let secret = TotpSecret::new("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ".into());
        store.save_pending(1, &secret).await.unwrap();
        assert!(!store.record(1).await.unwrap().unwrap().enabled);
        assert!(store.enable(1, &["a".into(), "b".into()]).await.unwrap());
        assert!(!store.enable(1, &[]).await.unwrap());
        // A new pending key must not replace an enabled one.
        store
            .save_pending(1, &TotpSecret::new("OTHER".into()))
            .await
            .unwrap();
        assert_eq!(store.record(1).await.unwrap().unwrap().secret, secret);
        assert_eq!(store.enabled_users().await.unwrap(), vec![1]);
        assert!(store.disable(1).await.unwrap());
        assert!(store.record(1).await.unwrap().is_none());
        assert_eq!(store.recovery_codes_left(1).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn steps_and_recovery_codes_are_single_use() {
        let store = store_with_user().await;
        store
            .save_pending(1, &TotpSecret::new("KEY".into()))
            .await
            .unwrap();
        store.enable(1, &["a".into(), "b".into()]).await.unwrap();
        assert!(store.accept_step(1, 10).await.unwrap());
        assert!(!store.accept_step(1, 10).await.unwrap());
        assert!(!store.accept_step(1, 9).await.unwrap());
        assert!(store.accept_step(1, 11).await.unwrap());
        assert!(store.use_recovery_code(1, "a").await.unwrap());
        assert!(!store.use_recovery_code(1, "a").await.unwrap());
        assert_eq!(store.recovery_codes_left(1).await.unwrap(), 1);
        store.replace_recovery_codes(1, &["c".into()]).await.unwrap();
        assert!(!store.use_recovery_code(1, "b").await.unwrap());
        assert!(store.use_recovery_code(1, "c").await.unwrap());
    }
}
