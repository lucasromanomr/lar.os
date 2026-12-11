use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::notifications::{
    Category, KEEP_AT_MOST, Level, NewNotification, Notification, NotificationStore,
};
use sqlx::SqlitePool;

/// Notifications in the `notifications_entries` table.
#[derive(Debug, Clone)]
pub struct SqliteNotificationStore {
    pool: SqlitePool,
}

impl SqliteNotificationStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    category: String,
    level: String,
    code: String,
    params: String,
    message: String,
    created_at: i64,
    read: bool,
}

macro_rules! columns {
    () => {
        "id, category, level, code, params, message, created_at, read"
    };
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

impl TryFrom<Row> for Notification {
    type Error = DomainError;

    fn try_from(r: Row) -> Result<Self, DomainError> {
        let stored = |e: DomainError| DomainError::external("stored notification", e);
        let params: Vec<(String, String)> = serde_json::from_str(&r.params).unwrap_or_default();
        let mut event = NewNotification::new(
            Category::parse(&r.category).map_err(stored)?,
            Level::parse(&r.level).map_err(stored)?,
            &r.code,
            r.message,
        );
        event.params = params;
        Ok(Self {
            id: r.id,
            event,
            created_at: UNIX_EPOCH + Duration::from_secs(u64::try_from(r.created_at).unwrap_or(0)),
            read: r.read,
        })
    }
}

fn not_found(id: i64) -> DomainError {
    DomainError::NotFound(format!("notification {id}"))
}

#[async_trait]
impl NotificationStore for SqliteNotificationStore {
    async fn add(&self, n: &NewNotification, at: SystemTime) -> Result<Notification, DomainError> {
        let secs = at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let params =
            serde_json::to_string(&n.params).map_err(|e| DomainError::external("notification params", e))?;
        let mut tx = self.pool.begin().await.map_err(db)?;
        let row: Row = sqlx::query_as(concat!(
            "INSERT INTO notifications_entries (category, level, code, params, message, created_at)
             VALUES (?, ?, ?, ?, ?, ?) RETURNING ",
            columns!()
        ))
        .bind(n.category.as_str())
        .bind(n.level.as_str())
        .bind(&n.code)
        .bind(params)
        .bind(&n.message)
        .bind(i64::try_from(secs).unwrap_or(i64::MAX))
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        sqlx::query(
            "DELETE FROM notifications_entries WHERE id NOT IN
             (SELECT id FROM notifications_entries ORDER BY id DESC LIMIT ?)",
        )
        .bind(KEEP_AT_MOST)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        row.try_into()
    }

    async fn list(&self, limit: u32) -> Result<Vec<Notification>, DomainError> {
        let rows: Vec<Row> = sqlx::query_as(concat!(
            "SELECT ",
            columns!(),
            " FROM notifications_entries ORDER BY id DESC LIMIT ?"
        ))
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        rows.into_iter().map(Notification::try_from).collect()
    }

    async fn unread(&self) -> Result<u32, DomainError> {
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM notifications_entries WHERE read = 0")
            .fetch_one(&self.pool)
            .await
            .map_err(db)?;
        Ok(u32::try_from(n).unwrap_or(u32::MAX))
    }

    async fn mark_read(&self, id: i64) -> Result<(), DomainError> {
        let done = sqlx::query("UPDATE notifications_entries SET read = 1 WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            Err(not_found(id))
        } else {
            Ok(())
        }
    }

    async fn mark_all_read(&self) -> Result<(), DomainError> {
        sqlx::query("UPDATE notifications_entries SET read = 1 WHERE read = 0")
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn remove(&self, id: i64) -> Result<(), DomainError> {
        let done = sqlx::query("DELETE FROM notifications_entries WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            Err(not_found(id))
        } else {
            Ok(())
        }
    }

    async fn clear(&self) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM notifications_entries")
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::db;

    fn event(code: &str) -> NewNotification {
        NewNotification::new(Category::Disks, Level::Warning, code, "msg").with("disk", "sda")
    }

    #[tokio::test]
    async fn adds_lists_marks_and_removes() {
        let store = SqliteNotificationStore::new(db::memory().await.unwrap());
        let at = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let a = store.add(&event("a"), at).await.unwrap();
        let b = store.add(&event("b"), at).await.unwrap();
        assert_eq!(a.event.param("disk"), Some("sda"));
        assert_eq!(a.created_at, at);
        assert_eq!(store.unread().await.unwrap(), 2);
        let list = store.list(10).await.unwrap();
        assert_eq!(list.iter().map(|n| n.id).collect::<Vec<_>>(), [b.id, a.id]);
        store.mark_read(a.id).await.unwrap();
        assert_eq!(store.unread().await.unwrap(), 1);
        store.mark_all_read().await.unwrap();
        assert_eq!(store.unread().await.unwrap(), 0);
        store.remove(a.id).await.unwrap();
        assert!(matches!(store.remove(a.id).await, Err(DomainError::NotFound(_))));
        assert!(matches!(
            store.mark_read(a.id).await,
            Err(DomainError::NotFound(_))
        ));
        store.clear().await.unwrap();
        assert!(store.list(10).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn keeps_only_the_newest() {
        let store = SqliteNotificationStore::new(db::memory().await.unwrap());
        for i in 0..KEEP_AT_MOST + 3 {
            store.add(&event(&format!("c{i}")), UNIX_EPOCH).await.unwrap();
        }
        let all = store.list(KEEP_AT_MOST + 10).await.unwrap();
        assert_eq!(all.len(), KEEP_AT_MOST as usize);
        assert_eq!(all.last().unwrap().event.code, "c3");
    }
}
