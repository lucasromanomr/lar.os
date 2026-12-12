//! Cached logical home sizes and the alert latch.
use super::SqliteAppAccessStore;
use super::sqlite_app_access_store::db;
use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::app_access::{HomeSize, HomeSizes, warning_due};
use lar_domain::auth::Username;
use lar_domain::files::TreeInfo;
use sqlx::Row;

#[async_trait]
impl HomeSizes for SqliteAppAccessStore {
    async fn read(&self, member: Option<i64>) -> Result<Vec<HomeSize>, DomainError> {
        let rows = sqlx::query("SELECT u.id,u.username,h.limit_mib,h.bytes,coalesce(h.partial,0) AS partial,h.sampled_at
            FROM auth_users u LEFT JOIN home_usage h ON h.user_id=u.id WHERE u.role='member' AND (? IS NULL OR u.id=?) ORDER BY u.username")
            .bind(member).bind(member).fetch_all(&self.pool).await.map_err(db)?;
        rows.into_iter()
            .map(|row| {
                Ok(HomeSize {
                    user: row.get("id"),
                    username: Username::parse(row.get("username"))?,
                    limit_mib: row.get("limit_mib"),
                    bytes: row.get("bytes"),
                    partial: row.get("partial"),
                    sampled_at: row.get("sampled_at"),
                })
            })
            .collect()
    }

    async fn configure(&self, member: i64, limit_mib: Option<i64>) -> Result<(), DomainError> {
        let change = sqlx::query(
            "INSERT INTO home_usage(user_id,limit_mib)
            SELECT id,? FROM auth_users WHERE id=? AND role='member'
            ON CONFLICT(user_id) DO UPDATE SET limit_mib=excluded.limit_mib,
            warned=CASE WHEN limit_mib IS excluded.limit_mib THEN warned ELSE 0 END",
        )
        .bind(limit_mib)
        .bind(member)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        if change.rows_affected() == 0 {
            return Err(DomainError::NotFound("member".into()));
        }
        Ok(())
    }

    async fn record(&self, member: i64, info: TreeInfo) -> Result<bool, DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        sqlx::query("INSERT OR IGNORE INTO home_usage(user_id) SELECT id FROM auth_users WHERE id=? AND role='member'")
            .bind(member).execute(&mut *tx).await.map_err(db)?;
        let row: Option<(Option<i64>, bool)> = sqlx::query_as(
            "SELECT limit_mib,warned FROM home_usage
            JOIN auth_users ON id=user_id WHERE user_id=? AND role='member'",
        )
        .bind(member)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        let Some((limit, previous)) = row else {
            return Ok(false);
        };
        let warned = warning_due(info, limit, previous);
        sqlx::query(
            "UPDATE home_usage SET bytes=?,partial=?,sampled_at=unixepoch(),warned=? WHERE user_id=?",
        )
        .bind(i64::try_from(info.bytes).unwrap_or(i64::MAX))
        .bind(info.truncated)
        .bind(warned)
        .bind(member)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(warned && !previous)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn alert_once_per_crossing_and_never_return_another_member() {
        let pool = crate::db::memory().await.unwrap();
        sqlx::query("INSERT INTO auth_users (id,username,password_hash,role) VALUES (2,'ana','x','member'),(3,'sam','x','member')")
            .execute(&pool).await.unwrap();
        let store = SqliteAppAccessStore::new(pool);
        store.configure(2, Some(1)).await.unwrap();
        let sample = TreeInfo {
            bytes: 2_000_000,
            ..Default::default()
        };
        assert!(store.record(2, sample).await.unwrap());
        assert!(!store.record(2, sample).await.unwrap());
        assert!(!store.record(2, TreeInfo::default()).await.unwrap());
        assert!(store.record(2, sample).await.unwrap());
        let rows = store.read(Some(3)).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].bytes, None);
        assert!(store.configure(4, Some(1)).await.is_err());
    }
}
