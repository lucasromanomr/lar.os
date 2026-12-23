//! SQLite gate sessions owned by a live LarOS browser session.

use std::time::SystemTime;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::{Role, SessionDigest, User, Username};
use lar_domain::gateway::{GateSessionBinding, GateSessionStore, Hostname};
use sqlx::SqlitePool;

use crate::auth::sqlite_session_store::unix;

/// Persists only gate and parent digests. The parent owns expiry and revocation.
#[derive(Debug, Clone)]
pub struct SqliteGateSessionStore {
    pool: SqlitePool,
}

impl SqliteGateSessionStore {
    /// Uses LarOS's migrated pool with foreign keys enabled on each connection.
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct UserRow {
    id: i64,
    username: String,
    role: String,
}

impl UserRow {
    fn into_user(self) -> Result<User, DomainError> {
        Ok(User {
            id: self.id,
            username: Username::parse(&self.username)
                .map_err(|e| DomainError::external("stored username", e))?,
            role: Role::parse(&self.role).map_err(|e| DomainError::external("stored role", e))?,
        })
    }
}

#[async_trait]
impl GateSessionStore for SqliteGateSessionStore {
    async fn create(
        &self,
        token: &SessionDigest,
        host: &Hostname,
        parent: &SessionDigest,
        binding: GateSessionBinding<'_>,
        now: SystemTime,
    ) -> Result<bool, DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        let added = sqlx::query(
            "INSERT INTO gateway_gate_sessions (token_hash, hostname, app_id, parent_session_hash)
             SELECT ?, ?, ?, token_hash FROM auth_sessions
             WHERE token_hash = ? AND expires_at > ?
               AND ? = (SELECT revision FROM cloudflare_app_address_revision WHERE id = 1)",
        )
        .bind(token.as_bytes().as_slice())
        .bind(host.as_str())
        .bind(binding.app_id)
        .bind(parent.as_bytes().as_slice())
        .bind(unix(now))
        .bind(binding.revision)
        .execute(&mut *tx)
        .await
        .map_err(db)?
        .rows_affected()
            == 1;
        if added {
            // Allow a few overlapping tab exchanges whose responses may arrive out of order.
            sqlx::query(
                "DELETE FROM gateway_gate_sessions WHERE rowid IN (
                    SELECT rowid FROM gateway_gate_sessions
                    WHERE parent_session_hash = ? AND hostname = ?
                    ORDER BY rowid DESC LIMIT -1 OFFSET 4
                )",
            )
            .bind(parent.as_bytes().as_slice())
            .bind(host.as_str())
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
        tx.commit().await.map_err(db)?;
        Ok(added)
    }

    async fn find_user(
        &self,
        token: &SessionDigest,
        host: &Hostname,
        app_id: Option<&str>,
        now: SystemTime,
    ) -> Result<Option<User>, DomainError> {
        sqlx::query_as::<_, UserRow>(
            "SELECT u.id, u.username, u.role FROM gateway_gate_sessions g
             JOIN auth_sessions s ON s.token_hash = g.parent_session_hash
             JOIN auth_users u ON u.id = s.user_id
             WHERE g.token_hash = ? AND g.hostname = ? AND g.app_id IS ? AND s.expires_at > ?",
        )
        .bind(token.as_bytes().as_slice())
        .bind(host.as_str())
        .bind(app_id)
        .bind(unix(now))
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?
        .map(UserRow::into_user)
        .transpose()
    }

    async fn delete(&self, token: &SessionDigest, host: &Hostname) -> Result<(), DomainError> {
        sqlx::query(
            "DELETE FROM gateway_gate_sessions WHERE hostname = ? AND parent_session_hash = (
                SELECT parent_session_hash FROM gateway_gate_sessions WHERE token_hash = ? AND hostname = ?
             )",
        )
        .bind(host.as_str())
        .bind(token.as_bytes().as_slice())
        .bind(host.as_str())
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }
}

fn db(error: sqlx::Error) -> DomainError {
    DomainError::external("database", error)
}

#[cfg(test)]
mod tests;
