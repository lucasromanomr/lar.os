//! Backup plans in the `backups_plans` table.

use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::backups::{
    AppSelection, BackupPassword, BackupPlan, NewPlan, PlanId, PlanSettings, PlanStore, Retention,
};
use lar_domain::files::RelativePath;
use sqlx::SqlitePool;

use super::db;

/// Plans in SQLite.
#[derive(Debug, Clone)]
pub struct SqlitePlanStore {
    pool: SqlitePool,
}

impl SqlitePlanStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

/// The columns every query reads, as a literal so queries stay static strings.
macro_rules! columns {
    () => {
        "id, name, folder, password, system, apps_all, apps, folders, \
         keep_last, keep_daily, keep_weekly, keep_monthly, stop_apps, created_at"
    };
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    name: String,
    folder: String,
    password: String,
    system: bool,
    apps_all: bool,
    apps: String,
    folders: String,
    keep_last: i64,
    keep_daily: i64,
    keep_weekly: i64,
    keep_monthly: i64,
    stop_apps: bool,
    created_at: i64,
}

fn stored(e: impl std::fmt::Display) -> DomainError {
    DomainError::external("stored backup plan", e)
}

fn count(n: i64) -> Result<u16, DomainError> {
    u16::try_from(n).map_err(stored)
}

impl TryFrom<Row> for BackupPlan {
    type Error = DomainError;

    fn try_from(r: Row) -> Result<Self, DomainError> {
        let apps: Vec<String> = serde_json::from_str(&r.apps).map_err(stored)?;
        let folders: Vec<String> = serde_json::from_str(&r.folders).map_err(stored)?;
        let apps = if r.apps_all {
            AppSelection::All
        } else {
            AppSelection::Only(
                apps.iter()
                    .map(|a| AppId::parse(a))
                    .collect::<Result<_, _>>()
                    .map_err(stored)?,
            )
        };
        Ok(Self {
            id: PlanId(r.id),
            settings: PlanSettings {
                name: r.name,
                system: r.system,
                apps,
                folders: folders
                    .iter()
                    .map(|f| RelativePath::parse(f))
                    .collect::<Result<_, _>>()
                    .map_err(stored)?,
                retention: Retention::new(
                    count(r.keep_last)?,
                    count(r.keep_daily)?,
                    count(r.keep_weekly)?,
                    count(r.keep_monthly)?,
                )
                .map_err(stored)?,
                stop_apps: r.stop_apps,
            },
            folder: RelativePath::parse(&r.folder).map_err(stored)?,
            password: BackupPassword::parse(&r.password).map_err(stored)?,
            created_at: SystemTime::UNIX_EPOCH
                + Duration::from_secs(u64::try_from(r.created_at).unwrap_or(0)),
        })
    }
}

/// The JSON columns of a plan's settings.
fn lists(s: &PlanSettings) -> (bool, String, String) {
    let (all, ids) = match &s.apps {
        AppSelection::All => (true, Vec::new()),
        AppSelection::Only(ids) => (false, ids.iter().map(AppId::as_str).collect()),
    };
    let folders: Vec<&str> = s.folders.iter().map(RelativePath::as_str).collect();
    (all, json(&ids), json(&folders))
}

/// A list of strings as a JSON array; strings cannot fail to encode.
fn json(list: &[&str]) -> String {
    serde_json::to_string(list).unwrap_or_else(|_| "[]".to_owned())
}

fn secs(t: SystemTime) -> i64 {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[async_trait]
impl PlanStore for SqlitePlanStore {
    async fn list(&self) -> Result<Vec<BackupPlan>, DomainError> {
        let rows: Vec<Row> =
            sqlx::query_as(concat!("SELECT ", columns!(), " FROM backups_plans ORDER BY id"))
                .fetch_all(&self.pool)
                .await
                .map_err(db)?;
        rows.into_iter().map(BackupPlan::try_from).collect()
    }

    async fn get(&self, id: PlanId) -> Result<Option<BackupPlan>, DomainError> {
        let row: Option<Row> =
            sqlx::query_as(concat!("SELECT ", columns!(), " FROM backups_plans WHERE id = ?"))
                .bind(id.0)
                .fetch_optional(&self.pool)
                .await
                .map_err(db)?;
        row.map(BackupPlan::try_from).transpose()
    }

    async fn insert(&self, plan: &NewPlan, at: SystemTime) -> Result<BackupPlan, DomainError> {
        let s = &plan.settings;
        let (all, apps, folders) = lists(s);
        let row: Row = sqlx::query_as(concat!(
            "INSERT INTO backups_plans (name, folder, password, system, apps_all, apps, folders, \
             keep_last, keep_daily, keep_weekly, keep_monthly, stop_apps, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING ",
            columns!()
        ))
        .bind(s.name.trim())
        .bind(plan.folder.as_str())
        .bind(plan.password.expose())
        .bind(s.system)
        .bind(all)
        .bind(apps)
        .bind(folders)
        .bind(s.retention.last)
        .bind(s.retention.daily)
        .bind(s.retention.weekly)
        .bind(s.retention.monthly)
        .bind(s.stop_apps)
        .bind(secs(at))
        .fetch_one(&self.pool)
        .await
        .map_err(|e| match &e {
            sqlx::Error::Database(d) if d.is_unique_violation() => DomainError::conflict(
                "backup_folder_in_use",
                format!("another plan already writes to {}", plan.folder),
            ),
            _ => db(e),
        })?;
        row.try_into()
    }

    async fn update(&self, id: PlanId, s: &PlanSettings) -> Result<(), DomainError> {
        let (all, apps, folders) = lists(s);
        let done = sqlx::query(
            "UPDATE backups_plans SET name = ?, system = ?, apps_all = ?, apps = ?, folders = ?, \
             keep_last = ?, keep_daily = ?, keep_weekly = ?, keep_monthly = ?, stop_apps = ? WHERE id = ?",
        )
        .bind(s.name.trim())
        .bind(s.system)
        .bind(all)
        .bind(apps)
        .bind(folders)
        .bind(s.retention.last)
        .bind(s.retention.daily)
        .bind(s.retention.weekly)
        .bind(s.retention.monthly)
        .bind(s.stop_apps)
        .bind(id.0)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(DomainError::NotFound(format!("backup plan {}", id.0)));
        }
        Ok(())
    }

    async fn delete(&self, id: PlanId) -> Result<bool, DomainError> {
        let done = sqlx::query("DELETE FROM backups_plans WHERE id = ?")
            .bind(id.0)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(done.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn plan() -> NewPlan {
        NewPlan {
            settings: PlanSettings {
                name: "Daily".into(),
                system: true,
                apps: AppSelection::Only(vec![AppId::parse("jellyfin").unwrap()]),
                folders: vec![RelativePath::parse("Documents").unwrap()],
                retention: Retention::default(),
                stop_apps: false,
            },
            folder: RelativePath::parse("Volumes/Disk/Backups").unwrap(),
            password: BackupPassword::parse("a long secret phrase").unwrap(),
        }
    }

    #[tokio::test]
    async fn keeps_plans() {
        let store = SqlitePlanStore::new(db::memory().await.unwrap());
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
        let saved = store.insert(&plan(), at).await.unwrap();
        assert_eq!(saved.settings, plan().settings);
        assert_eq!(saved.created_at, at);
        let err = store.insert(&plan(), at).await.unwrap_err();
        assert_eq!(err.code(), Some("backup_folder_in_use"));

        let mut settings = plan().settings;
        settings.apps = AppSelection::All;
        settings.retention = Retention::new(1, 0, 0, 0).unwrap();
        store.update(saved.id, &settings).await.unwrap();
        let got = store.get(saved.id).await.unwrap().unwrap();
        assert_eq!(got.settings, settings);
        assert_eq!(got.password, plan().password);
        assert_eq!(store.list().await.unwrap().len(), 1);
        assert!(store.delete(saved.id).await.unwrap());
        assert!(store.get(saved.id).await.unwrap().is_none());
        assert!(store.update(saved.id, &settings).await.is_err());
    }
}
