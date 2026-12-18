//! `app_access_grants`: one row per member and granted app.

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::app_access::{AppAccessStore, GrantedApps};
use sqlx::SqlitePool;

/// Grants kept in `app_access_grants`.
#[derive(Debug, Clone)]
pub struct SqliteAppAccessStore {
    pub(super) pool: SqlitePool,
}

impl SqliteAppAccessStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

pub(super) fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl AppAccessStore for SqliteAppAccessStore {
    async fn granted(&self, user_id: i64) -> Result<GrantedApps, DomainError> {
        let ids: Vec<String> = sqlx::query_scalar("SELECT app_id FROM app_access_grants WHERE user_id = ?")
            .bind(user_id)
            .fetch_all(&self.pool)
            .await
            .map_err(db)?;
        GrantedApps::parse(ids.iter().map(String::as_str))
    }

    async fn effective(&self, user_id: i64) -> Result<GrantedApps, DomainError> {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT app_id FROM app_access_grants WHERE user_id=? UNION
             SELECT g.app_id FROM app_group_grants g JOIN app_group_members m USING(group_id) WHERE m.user_id=?",
        )
        .bind(user_id).bind(user_id).fetch_all(&self.pool).await.map_err(db)?;
        let mut result = GrantedApps::default();
        for batch in ids.chunks(lar_domain::app_access::MAX_GRANTS) {
            result.extend(GrantedApps::parse(batch.iter().map(String::as_str))?);
        }
        Ok(result)
    }

    async fn replace(&self, user_id: i64, apps: &GrantedApps) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM auth_users WHERE id = ?")
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
        if exists.is_none() {
            return Err(DomainError::NotFound(format!("user {user_id}")));
        }
        sqlx::query("DELETE FROM app_access_grants WHERE user_id = ?")
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        for app in apps.iter() {
            sqlx::query("INSERT INTO app_access_grants (user_id, app_id) VALUES (?, ?)")
                .bind(user_id)
                .bind(app)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
        }
        tx.commit().await.map_err(db)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[tokio::test]
    async fn replaces_grants_per_user() {
        let pool = db::memory().await.unwrap();
        sqlx::query("INSERT INTO auth_users (id, username, password_hash) VALUES (2, 'ana', 'x')")
            .execute(&pool)
            .await
            .unwrap();
        let store = SqliteAppAccessStore::new(pool);
        assert_eq!(store.granted(2).await.unwrap(), GrantedApps::default());
        store
            .replace(2, &GrantedApps::parse(["immich", "plex"]).unwrap())
            .await
            .unwrap();
        store
            .replace(2, &GrantedApps::parse(["plex"]).unwrap())
            .await
            .unwrap();
        assert_eq!(
            store.granted(2).await.unwrap(),
            GrantedApps::parse(["plex"]).unwrap()
        );
        assert!(matches!(
            store.replace(9, &GrantedApps::default()).await,
            Err(DomainError::NotFound(_))
        ));
    }
}
