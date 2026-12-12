//! Keep membership, assignment and the group revision under one SQLite transaction.
use super::SqliteAppAccessStore;
use super::sqlite_app_access_store::db;
use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::app_access::{AccessGroup, GroupStore};

fn stale() -> DomainError {
    DomainError::conflict("app_group_changed", "reload the changed group")
}

fn name_error(err: sqlx::Error) -> DomainError {
    if err
        .as_database_error()
        .is_some_and(sqlx::error::DatabaseError::is_unique_violation)
    {
        DomainError::conflict("app_group_exists", "group name already used")
    } else {
        db(err)
    }
}

#[async_trait]
impl GroupStore for SqliteAppAccessStore {
    async fn list(&self) -> Result<Vec<AccessGroup>, DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        let rows: Vec<(i64, i64, String)> =
            sqlx::query_as("SELECT id, revision, name FROM app_access_groups ORDER BY name")
                .fetch_all(&mut *tx)
                .await
                .map_err(db)?;
        let mut groups = Vec::new();
        for (id, revision, name) in rows {
            let members =
                sqlx::query_scalar::<_, i64>("SELECT user_id FROM app_group_members WHERE group_id=?")
                    .bind(id)
                    .fetch_all(&mut *tx)
                    .await
                    .map_err(db)?;
            let apps =
                sqlx::query_scalar::<_, String>("SELECT app_id FROM app_group_grants WHERE group_id=?")
                    .bind(id)
                    .fetch_all(&mut *tx)
                    .await
                    .map_err(db)?;
            groups.push(AccessGroup::parse(Some(id), revision, &name, &members, &apps)?);
        }
        tx.commit().await.map_err(db)?;
        Ok(groups)
    }

    async fn save(&self, mut group: AccessGroup) -> Result<AccessGroup, DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        let id = if let Some(id) = group.id {
            let result = sqlx::query(
                "UPDATE app_access_groups SET name=?,revision=revision+1 WHERE id=? AND revision=?",
            )
            .bind(&group.name)
            .bind(id)
            .bind(group.revision)
            .execute(&mut *tx)
            .await
            .map_err(name_error)?;
            if result.rows_affected() != 1 {
                return Err(stale());
            }
            for query in [
                "DELETE FROM app_group_members WHERE group_id=?",
                "DELETE FROM app_group_grants WHERE group_id=?",
            ] {
                sqlx::query(query).bind(id).execute(&mut *tx).await.map_err(db)?;
            }
            id
        } else {
            sqlx::query("INSERT INTO app_access_groups(name) VALUES(?)")
                .bind(&group.name)
                .execute(&mut *tx)
                .await
                .map_err(name_error)?
                .last_insert_rowid()
        };
        for user in &group.members {
            let row = sqlx::query(
                "INSERT INTO app_group_members SELECT ?,id FROM auth_users WHERE id=? AND role='member'",
            )
            .bind(id)
            .bind(user)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
            if row.rows_affected() != 1 {
                return Err(stale());
            }
        }
        for app in group.apps.iter() {
            sqlx::query("INSERT INTO app_group_grants(group_id,app_id) VALUES(?,?)")
                .bind(id)
                .bind(app)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
        }
        tx.commit().await.map_err(db)?;
        group.id = Some(id);
        group.revision += 1;
        Ok(group)
    }

    async fn remove(&self, id: i64, revision: i64) -> Result<(), DomainError> {
        let changed = sqlx::query("DELETE FROM app_access_groups WHERE id=? AND revision=?")
            .bind(id)
            .bind(revision)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if changed.rows_affected() == 0 {
            return Err(stale());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lar_domain::app_access::{AppAccessStore, GrantedApps};

    #[tokio::test]
    async fn removing_one_source_keeps_the_others_and_failed_edits_are_atomic() {
        let db = crate::db::memory().await.unwrap();
        sqlx::query("INSERT INTO auth_users (id,username,password_hash,role) VALUES(2,'ana','x','member'),(3,'marc','x','admin')")
            .execute(&db).await.unwrap();
        let store = SqliteAppAccessStore::new(db.clone());
        let direct = GrantedApps::parse(["notes"]).unwrap();
        store.replace(2, &direct).await.unwrap();
        let create =
            |name| AccessGroup::parse(None, 0, name, &[2], &["photos".into(), "notes".into()]).unwrap();
        let mut group = store.save(create("Family")).await.unwrap();
        let other = store.save(create("Weekend")).await.unwrap();
        assert_eq!(store.list().await.unwrap().len(), 2);
        assert_eq!(store.granted(2).await.unwrap(), direct);
        assert!(store.save(create("FAMILY")).await.is_err());
        let id = group.id.unwrap();
        group.members.insert(3);
        assert!(store.save(group.clone()).await.is_err());
        store.remove(other.id.unwrap(), other.revision).await.unwrap();
        assert!(store.effective(2).await.unwrap().allows("photos"));
        group.members.clear();
        store.save(group.clone()).await.unwrap();
        assert!(store.save(group.clone()).await.is_err());
        assert!(store.remove(id, group.revision).await.is_err());
        assert_eq!(store.effective(2).await.unwrap(), direct);
        store.remove(id, group.revision + 1).await.unwrap();
        assert!(store.list().await.unwrap().is_empty());
    }
}
