use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::Username;
use lar_domain::files::RelativePath;
use lar_domain::shares::{Share, ShareId, ShareName, ShareSpec, ShareStore, TimeMachine};
use sqlx::SqlitePool;

/// Shares in `shares_items`, the Time Machine destination in `shares_time_machine`.
#[derive(Debug, Clone)]
pub struct SqliteShareStore {
    pool: SqlitePool,
}

impl SqliteShareStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct ShareRow {
    id: i64,
    name: String,
    path: String,
    read_only: bool,
    guest_access: bool,
    users: String,
}

impl ShareRow {
    fn into_share(self) -> Result<Share, DomainError> {
        let spec = ShareSpec::new(
            ShareName::parse(&self.name)?,
            RelativePath::parse(&self.path)?,
            self.read_only,
            self.guest_access,
            decode_users(&self.users)?,
        )?;
        Ok(Share {
            id: ShareId(self.id),
            spec,
        })
    }
}

#[derive(sqlx::FromRow)]
struct TimeMachineRow {
    enabled: bool,
    name: String,
    path: String,
    quota_gb: Option<i64>,
    users: String,
}

impl TimeMachineRow {
    fn into_time_machine(self) -> Result<TimeMachine, DomainError> {
        let quota = self
            .quota_gb
            .map(|q| u32::try_from(q).map_err(|_| DomainError::Invalid("quota out of range".into())))
            .transpose()?;
        TimeMachine::new(
            self.enabled,
            ShareName::parse(&self.name)?,
            RelativePath::parse(&self.path)?,
            quota,
            decode_users(&self.users)?,
        )
    }
}

fn decode_users(json: &str) -> Result<Vec<Username>, DomainError> {
    let names: Vec<String> =
        serde_json::from_str(json).map_err(|e| DomainError::Invalid(format!("bad user list: {e}")))?;
    names.iter().map(|n| Username::parse(n)).collect()
}

fn encode_users(users: &[Username]) -> String {
    serde_json::Value::from(users.iter().map(|u| u.as_str()).collect::<Vec<_>>()).to_string()
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

/// A unique-name clash becomes `Conflict`; anything else is a database failure.
fn write_error(e: sqlx::Error, name: &ShareName) -> DomainError {
    match e.as_database_error() {
        Some(d) if d.is_unique_violation() => {
            DomainError::Conflict(format!("a share named {name} already exists"))
        }
        _ => db(e),
    }
}

const SELECT: &str = "SELECT id, name, path, read_only, guest_access, users FROM shares_items";

#[async_trait]
impl ShareStore for SqliteShareStore {
    async fn list(&self) -> Result<Vec<Share>, DomainError> {
        let rows: Vec<ShareRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{SELECT} ORDER BY name COLLATE NOCASE, id"
        )))
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        // A row that no longer meets the rules (edited by hand) is skipped, not fatal.
        Ok(rows
            .into_iter()
            .filter_map(|row| {
                let id = row.id;
                row.into_share()
                    .inspect_err(|e| tracing::warn!(id, error = %e, "skipping unreadable share row"))
                    .ok()
            })
            .collect())
    }

    async fn insert(&self, spec: &ShareSpec) -> Result<Share, DomainError> {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO shares_items (name, path, read_only, guest_access, users)
             VALUES (?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(spec.name().as_str())
        .bind(spec.path().as_str())
        .bind(spec.read_only())
        .bind(spec.guest_access())
        .bind(encode_users(spec.users()))
        .fetch_one(&self.pool)
        .await
        .map_err(|e| write_error(e, spec.name()))?;
        Ok(Share {
            id: ShareId(id),
            spec: spec.clone(),
        })
    }

    async fn update(&self, share: &Share) -> Result<(), DomainError> {
        let spec = &share.spec;
        let done = sqlx::query(
            "UPDATE shares_items SET name = ?, path = ?, read_only = ?, guest_access = ?, users = ?
             WHERE id = ?",
        )
        .bind(spec.name().as_str())
        .bind(spec.path().as_str())
        .bind(spec.read_only())
        .bind(spec.guest_access())
        .bind(encode_users(spec.users()))
        .bind(share.id.0)
        .execute(&self.pool)
        .await
        .map_err(|e| write_error(e, spec.name()))?;
        if done.rows_affected() == 0 {
            return Err(DomainError::NotFound(format!("share {}", share.id.0)));
        }
        Ok(())
    }

    async fn delete(&self, id: ShareId) -> Result<(), DomainError> {
        let done = sqlx::query("DELETE FROM shares_items WHERE id = ?")
            .bind(id.0)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(DomainError::NotFound(format!("share {}", id.0)));
        }
        Ok(())
    }

    async fn time_machine(&self) -> Result<TimeMachine, DomainError> {
        let row: Option<TimeMachineRow> = sqlx::query_as(
            "SELECT enabled, name, path, quota_gb, users FROM shares_time_machine WHERE id = 1",
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        let Some(row) = row else {
            return Ok(TimeMachine::default());
        };
        Ok(row.into_time_machine().unwrap_or_else(|e| {
            tracing::warn!(error = %e, "unreadable Time Machine row; using the defaults");
            TimeMachine::default()
        }))
    }

    async fn save_time_machine(&self, tm: &TimeMachine) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO shares_time_machine (id, enabled, name, path, quota_gb, users)
             VALUES (1, ?, ?, ?, ?, ?)
             ON CONFLICT (id) DO UPDATE SET enabled = excluded.enabled, name = excluded.name,
                path = excluded.path, quota_gb = excluded.quota_gb, users = excluded.users",
        )
        .bind(tm.enabled())
        .bind(tm.name().as_str())
        .bind(tm.path().as_str())
        .bind(tm.quota_gb().map(i64::from))
        .bind(encode_users(tm.users()))
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn spec(name: &str, path: &str, users: &[&str]) -> ShareSpec {
        ShareSpec::new(
            ShareName::parse(name).unwrap(),
            RelativePath::parse(path).unwrap(),
            true,
            false,
            users.iter().map(|u| Username::parse(u).unwrap()).collect(),
        )
        .unwrap()
    }

    async fn store() -> SqliteShareStore {
        SqliteShareStore::new(db::memory().await.unwrap())
    }

    #[tokio::test]
    async fn round_trips_and_sorts_by_name_without_case() {
        let store = store().await;
        let b = store.insert(&spec("beta", "B", &["lucas"])).await.unwrap();
        store
            .insert(&spec("Alpha", "A/x y", &["ana", "lucas"]))
            .await
            .unwrap();
        let all = store.list().await.unwrap();
        assert_eq!(all[0].spec, spec("Alpha", "A/x y", &["ana", "lucas"]));
        assert_eq!(all[1], b);
    }

    #[tokio::test]
    async fn names_are_unique_without_case() {
        let store = store().await;
        let a = store.insert(&spec("Media", "A", &["lucas"])).await.unwrap();
        let err = store.insert(&spec("MEDIA", "B", &["lucas"])).await.unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)), "{err:?}");
        let b = store.insert(&spec("Docs", "B", &["lucas"])).await.unwrap();
        let clash = Share {
            id: b.id,
            spec: spec("media", "B", &["lucas"]),
        };
        let err = store.update(&clash).await.unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)), "{err:?}");
        let renamed = Share {
            id: a.id,
            spec: spec("media", "A", &["lucas"]),
        };
        store.update(&renamed).await.unwrap();
    }

    #[tokio::test]
    async fn unknown_ids_are_not_found() {
        let store = store().await;
        let ghost = Share {
            id: ShareId(9),
            spec: spec("Media", "A", &["lucas"]),
        };
        assert!(matches!(
            store.update(&ghost).await,
            Err(DomainError::NotFound(_))
        ));
        assert!(matches!(
            store.delete(ShareId(9)).await,
            Err(DomainError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn time_machine_defaults_then_round_trips() {
        let store = store().await;
        assert_eq!(store.time_machine().await.unwrap(), TimeMachine::default());
        let tm = TimeMachine::new(
            true,
            ShareName::parse("Backups").unwrap(),
            RelativePath::parse("TM").unwrap(),
            Some(750),
            vec![Username::parse("lucas").unwrap()],
        )
        .unwrap();
        store.save_time_machine(&tm).await.unwrap();
        store.save_time_machine(&tm).await.unwrap();
        assert_eq!(store.time_machine().await.unwrap(), tm);
    }

    #[tokio::test]
    async fn hand_edited_rows_are_skipped() {
        let pool = db::memory().await.unwrap();
        sqlx::query("INSERT INTO shares_items (name, path, users) VALUES ('bad]name', 'x', '[]')")
            .execute(&pool)
            .await
            .unwrap();
        let store = SqliteShareStore::new(pool);
        store.insert(&spec("Good", "G", &["lucas"])).await.unwrap();
        let all = store.list().await.unwrap();
        assert_eq!(all.len(), 1);
    }
}
