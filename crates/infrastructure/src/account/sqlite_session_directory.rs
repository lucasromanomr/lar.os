use std::net::IpAddr;
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::account::{SessionClient, SessionDirectory, SessionInfo};
use lar_domain::auth::SessionToken;
use sqlx::SqlitePool;

use crate::auth::sqlite_session_store::{token_hash, unix};

/// Session details in `account_sessions`, next to `auth_sessions` (owned by auth).
#[derive(Debug, Clone)]
pub struct SqliteSessionDirectory {
    pool: SqlitePool,
}

impl SqliteSessionDirectory {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    created_at: i64,
    last_seen_at: i64,
    expires_at: i64,
    user_agent: Option<String>,
    ip: Option<String>,
    current: bool,
}

impl From<Row> for SessionInfo {
    fn from(row: Row) -> Self {
        Self {
            id: row.id,
            created_at: time(row.created_at),
            last_seen_at: time(row.last_seen_at),
            expires_at: time(row.expires_at),
            client: SessionClient {
                user_agent: row.user_agent,
                ip: row.ip.and_then(|ip| ip.parse::<IpAddr>().ok()),
            },
            current: row.current,
        }
    }
}

fn time(secs: i64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).unwrap_or(0))
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl SessionDirectory for SqliteSessionDirectory {
    async fn touch(
        &self,
        token: &SessionToken,
        client: &SessionClient,
        now: SystemTime,
    ) -> Result<(), DomainError> {
        let hash = token_hash(token);
        // Only for a session that exists; a just-ended one must not come back as a row.
        sqlx::query(
            "INSERT INTO account_sessions (token_hash, user_agent, ip, last_seen_at)
             SELECT ?1, ?2, ?3, ?4 WHERE EXISTS (SELECT 1 FROM auth_sessions WHERE token_hash = ?1)
             ON CONFLICT (token_hash) DO UPDATE SET
                 user_agent = coalesce(excluded.user_agent, user_agent),
                 ip = coalesce(excluded.ip, ip),
                 last_seen_at = excluded.last_seen_at",
        )
        .bind(hash)
        .bind(client.user_agent.as_deref())
        .bind(client.ip.map(|ip| ip.to_string()))
        .bind(unix(now))
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn list(
        &self,
        user_id: i64,
        current: &SessionToken,
        now: SystemTime,
    ) -> Result<Vec<SessionInfo>, DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        // Sessions opened before this table existed, or never used since, get their id here.
        sqlx::query(
            "INSERT OR IGNORE INTO account_sessions (token_hash, last_seen_at)
             SELECT token_hash, created_at FROM auth_sessions WHERE user_id = ?",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT a.id, s.created_at, a.last_seen_at, s.expires_at, a.user_agent, a.ip,
                    s.token_hash = ? AS current
             FROM auth_sessions s JOIN account_sessions a ON a.token_hash = s.token_hash
             WHERE s.user_id = ? AND s.expires_at > ?
             ORDER BY current DESC, a.last_seen_at DESC, a.id DESC",
        )
        .bind(token_hash(current))
        .bind(user_id)
        .bind(unix(now))
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(rows.into_iter().map(SessionInfo::from).collect())
    }

    async fn revoke(&self, user_id: i64, id: i64) -> Result<(), DomainError> {
        let done = sqlx::query(
            "DELETE FROM auth_sessions WHERE user_id = ?
             AND token_hash = (SELECT token_hash FROM account_sessions WHERE id = ?)",
        )
        .bind(user_id)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(DomainError::NotFound("session".into()));
        }
        Ok(())
    }

    async fn revoke_others(&self, user_id: i64, keep: &SessionToken) -> Result<u64, DomainError> {
        let done = sqlx::query("DELETE FROM auth_sessions WHERE user_id = ? AND token_hash != ?")
            .bind(user_id)
            .bind(token_hash(keep))
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(done.rows_affected())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::net::Ipv4Addr;

    use lar_domain::auth::{SessionStore, UserRepository, Username};

    use super::*;
    use crate::auth::{SqliteSessionStore, SqliteUserRepository};

    const DAY: Duration = Duration::from_secs(86_400);

    struct World {
        pool: SqlitePool,
        dir: SqliteSessionDirectory,
        sessions: SqliteSessionStore,
        user: i64,
        now: SystemTime,
    }

    async fn world() -> World {
        let pool = crate::db::memory().await.unwrap();
        let user = SqliteUserRepository::new(pool.clone())
            .create_first(&Username::parse("lucas").unwrap(), "h")
            .await
            .unwrap();
        World {
            dir: SqliteSessionDirectory::new(pool.clone()),
            sessions: SqliteSessionStore::new(pool.clone()),
            pool,
            user: user.id,
            now: SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
        }
    }

    impl World {
        async fn open(&self, byte: u8) -> SessionToken {
            let token = SessionToken::from_bytes([byte; 32]);
            self.sessions
                .create(&token, self.user, self.now, self.now + DAY)
                .await
                .unwrap();
            token
        }
    }

    #[tokio::test]
    async fn lists_with_details_and_marks_the_current_one() {
        let w = world().await;
        let (a, b) = (w.open(1).await, w.open(2).await);
        let ip = IpAddr::V4(Ipv4Addr::new(192, 168, 8, 10));
        let client = SessionClient::new(Some("Safari iPhone"), Some(ip));
        w.dir
            .touch(&b, &client, w.now + Duration::from_secs(60))
            .await
            .unwrap();

        let list = w.dir.list(w.user, &a, w.now).await.unwrap();
        assert_eq!(list.len(), 2);
        assert!(list[0].current, "the current session comes first");
        assert_eq!(list[1].client, client);
        assert_eq!(list[1].last_seen_at, w.now + Duration::from_secs(60));
        assert_ne!(list[0].id, list[1].id);
    }

    #[tokio::test]
    async fn touch_of_an_ended_session_adds_nothing() {
        let w = world().await;
        let token = SessionToken::from_bytes([9; 32]);
        w.dir
            .touch(&token, &SessionClient::default(), w.now)
            .await
            .unwrap();
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM account_sessions")
            .fetch_one(&w.pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
    }

    #[tokio::test]
    async fn revoke_one_only_for_its_owner() {
        let w = world().await;
        let (a, b) = (w.open(1).await, w.open(2).await);
        let list = w.dir.list(w.user, &a, w.now).await.unwrap();
        let other = list.iter().find(|s| !s.current).unwrap().id;
        assert!(matches!(
            w.dir.revoke(w.user + 1, other).await,
            Err(DomainError::NotFound(_))
        ));
        w.dir.revoke(w.user, other).await.unwrap();
        assert!(w.sessions.find_user(&b, w.now).await.unwrap().is_none());
        assert!(w.sessions.find_user(&a, w.now).await.unwrap().is_some());
        assert!(matches!(
            w.dir.revoke(w.user, other).await,
            Err(DomainError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn revoke_others_keeps_the_current_session() {
        let w = world().await;
        let a = w.open(1).await;
        w.open(2).await;
        w.open(3).await;
        assert_eq!(w.dir.revoke_others(w.user, &a).await.unwrap(), 2);
        let list = w.dir.list(w.user, &a, w.now).await.unwrap();
        assert_eq!(list.len(), 1);
        assert!(list[0].current);
    }
}
