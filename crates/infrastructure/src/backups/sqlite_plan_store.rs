//! Backup plans in the `backups_plans` table.

use std::time::SystemTime;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::backups::{
    BackupPlan, NewPlan, PlanId, PlanSettings, PlanStore, RestoreTest, Subject, TestOutcome,
};
use sqlx::SqlitePool;

use super::db;
use super::plan_row::{Row, columns, json, lists, secs, weekday};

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
             keep_last, keep_daily, keep_weekly, keep_monthly, stop_apps, created_at, \
             schedule_enabled, schedule_weekday, schedule_minute, restore_test, profile) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING ",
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
        .bind(s.schedule.enabled)
        .bind(weekday(&s.schedule))
        .bind(s.schedule.time.minute_of_day())
        .bind(s.restore_test)
        .bind(s.profile.as_str())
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

    async fn update(
        &self,
        id: PlanId,
        s: &PlanSettings,
        schedule_since: SystemTime,
    ) -> Result<(), DomainError> {
        let (all, apps, folders) = lists(s);
        let done = sqlx::query(
            "UPDATE backups_plans SET name = ?, system = ?, apps_all = ?, apps = ?, folders = ?, \
             keep_last = ?, keep_daily = ?, keep_weekly = ?, keep_monthly = ?, stop_apps = ?, \
             schedule_enabled = ?, schedule_weekday = ?, schedule_minute = ?, restore_test = ?, \
             schedule_since = ?, profile = ? WHERE id = ?",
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
        .bind(s.schedule.enabled)
        .bind(weekday(&s.schedule))
        .bind(s.schedule.time.minute_of_day())
        .bind(s.restore_test)
        .bind(secs(schedule_since))
        .bind(s.profile.as_str())
        .bind(id.0)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(DomainError::NotFound(format!("backup plan {}", id.0)));
        }
        Ok(())
    }

    async fn record_test(&self, id: PlanId, test: &RestoreTest) -> Result<(), DomainError> {
        let code = match &test.outcome {
            TestOutcome::Passed => None,
            TestOutcome::Failed { code } => Some(code.as_str()),
        };
        let stale: Vec<String> = test.stale.iter().map(Subject::tag).collect();
        let stale: Vec<&str> = stale.iter().map(String::as_str).collect();
        sqlx::query(
            "UPDATE backups_plans SET test_at = ?, test_code = ?, test_restored = ?, test_stale = ? \
             WHERE id = ?",
        )
        .bind(secs(test.at))
        .bind(code)
        .bind(test.restored.as_ref().map(Subject::tag))
        .bind(json(&stale))
        .bind(id.0)
        .execute(&self.pool)
        .await
        .map_err(db)?;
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
#[path = "sqlite_plan_store_tests.rs"]
mod tests;
