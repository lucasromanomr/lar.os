use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::activity::{ActivityStore, Change, KEEP_AT_MOST, NewChange};
use sqlx::SqlitePool;

/// The timeline in the `activity_changes` table, pruned to the newest `KEEP_AT_MOST` rows.
#[derive(Debug, Clone)]
pub struct SqliteActivityStore {
    pool: SqlitePool,
}

impl SqliteActivityStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    at: i64,
    user: String,
    method: String,
    path: String,
    status: i64,
    address: Option<String>,
}

impl From<Row> for Change {
    fn from(r: Row) -> Self {
        Self {
            id: r.id,
            at: UNIX_EPOCH + Duration::from_secs(u64::try_from(r.at).unwrap_or(0)),
            change: NewChange {
                user: r.user,
                method: r.method,
                path: r.path,
                status: u16::try_from(r.status).unwrap_or(0),
                address: r.address,
            },
        }
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl ActivityStore for SqliteActivityStore {
    async fn add(&self, c: &NewChange, at: SystemTime) -> Result<(), DomainError> {
        let at = at
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
        let mut tx = self.pool.begin().await.map_err(db)?;
        sqlx::query("INSERT INTO activity_changes (at, user, method, path, status, address) VALUES (?, ?, ?, ?, ?, ?)")
            .bind(at)
            .bind(&c.user)
            .bind(&c.method)
            .bind(&c.path)
            .bind(i64::from(c.status))
            .bind(c.address.as_deref())
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        sqlx::query("DELETE FROM activity_changes WHERE id <= (SELECT MAX(id) FROM activity_changes) - ?")
            .bind(KEEP_AT_MOST)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        tx.commit().await.map_err(db)
    }

    async fn list(&self, before: Option<i64>, limit: u32) -> Result<Vec<Change>, DomainError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT id, at, user, method, path, status, address FROM activity_changes \
             WHERE id < ? ORDER BY id DESC LIMIT ?",
        )
        .bind(before.unwrap_or(i64::MAX))
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        Ok(rows.into_iter().map(Change::from).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[tokio::test]
    async fn pages_newest_first() {
        let store = SqliteActivityStore::new(db::memory().await.unwrap());
        for i in 0..5 {
            let c = NewChange::new(
                "lucas",
                "POST",
                &format!("/api/v1/x/{i}"),
                200,
                Some("192.168.1.2".into()),
            );
            store
                .add(&c, UNIX_EPOCH + Duration::from_secs(100 + i))
                .await
                .unwrap();
        }
        let first = store.list(None, 2).await.unwrap();
        assert_eq!(
            first.iter().map(|c| c.change.path.as_str()).collect::<Vec<_>>(),
            ["/api/v1/x/4", "/api/v1/x/3"]
        );
        let next = store.list(Some(first[1].id), 10).await.unwrap();
        assert_eq!(next.len(), 3);
        assert_eq!(next[2].at, UNIX_EPOCH + Duration::from_secs(100));
        assert_eq!(next[2].change.address.as_deref(), Some("192.168.1.2"));
    }
}
