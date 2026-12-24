//! Runs of backup plans in the `backups_runs` table.

use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::backups::{
    BackupRun, ItemOutcome, ItemResult, PlanId, RunId, RunState, RunStore, SnapshotId, Subject,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use super::db;

/// How many runs of each plan are kept.
const KEPT: i64 = 50;

/// Runs in SQLite; each plan keeps its last 50.
#[derive(Debug, Clone)]
pub struct SqliteRunStore {
    pool: SqlitePool,
}

impl SqliteRunStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    plan_id: i64,
    started_at: i64,
    finished_at: Option<i64>,
    state: String,
    items: String,
}

/// One item as stored in the `items` JSON.
#[derive(Serialize, Deserialize)]
struct StoredItem {
    tag: String,
    snapshot: Option<String>,
    added: u64,
    code: Option<String>,
    skipped: Vec<String>,
}

fn stored(e: impl std::fmt::Display) -> DomainError {
    DomainError::external("stored backup run", e)
}

fn time(secs: i64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).unwrap_or(0))
}

fn secs(t: SystemTime) -> i64 {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

fn state_text(s: RunState) -> &'static str {
    match s {
        RunState::Running => "running",
        RunState::Done => "done",
        RunState::Failed => "failed",
        RunState::Interrupted => "interrupted",
    }
}

fn state_of(text: &str) -> Result<RunState, DomainError> {
    Ok(match text {
        "running" => RunState::Running,
        "done" => RunState::Done,
        "failed" => RunState::Failed,
        "interrupted" => RunState::Interrupted,
        other => return Err(stored(format!("unknown state {other}"))),
    })
}

fn to_stored(i: &ItemResult) -> StoredItem {
    let (snapshot, added, code) = match &i.outcome {
        ItemOutcome::Done {
            snapshot,
            added_bytes,
        } => (Some(snapshot.to_string()), *added_bytes, None),
        ItemOutcome::Failed { code } => (None, 0, Some(code.clone())),
    };
    StoredItem {
        tag: i.subject.tag(),
        snapshot,
        added,
        code,
        skipped: i.skipped.clone(),
    }
}

fn from_stored(i: StoredItem) -> Result<ItemResult, DomainError> {
    let subject = Subject::from_tag(&i.tag).ok_or_else(|| stored(format!("unknown item {}", i.tag)))?;
    let outcome = match (i.snapshot, i.code) {
        (Some(id), _) => ItemOutcome::Done {
            snapshot: SnapshotId::parse(&id).map_err(stored)?,
            added_bytes: i.added,
        },
        (None, code) => ItemOutcome::Failed {
            code: code.unwrap_or_else(|| "internal".to_owned()),
        },
    };
    Ok(ItemResult {
        subject,
        outcome,
        skipped: i.skipped,
    })
}

impl TryFrom<Row> for BackupRun {
    type Error = DomainError;

    fn try_from(r: Row) -> Result<Self, DomainError> {
        let items: Vec<StoredItem> = serde_json::from_str(&r.items).map_err(stored)?;
        Ok(Self {
            id: RunId(r.id),
            plan: PlanId(r.plan_id),
            started_at: time(r.started_at),
            finished_at: r.finished_at.map(time),
            state: state_of(&r.state)?,
            items: items.into_iter().map(from_stored).collect::<Result<_, _>>()?,
        })
    }
}

#[async_trait]
impl RunStore for SqliteRunStore {
    async fn start(&self, plan: PlanId, at: SystemTime) -> Result<BackupRun, DomainError> {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO backups_runs (plan_id, started_at, state, items) VALUES (?, ?, 'running', '[]') RETURNING id",
        )
        .bind(plan.0)
        .bind(secs(at))
        .fetch_one(&self.pool)
        .await
        .map_err(db)?;
        sqlx::query(
            "DELETE FROM backups_runs WHERE plan_id = ? AND id NOT IN \
             (SELECT id FROM backups_runs WHERE plan_id = ? ORDER BY id DESC LIMIT ?)",
        )
        .bind(plan.0)
        .bind(plan.0)
        .bind(KEPT)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(BackupRun {
            id: RunId(id),
            plan,
            started_at: time(secs(at)),
            finished_at: None,
            state: RunState::Running,
            items: Vec::new(),
        })
    }

    async fn save(&self, run: &BackupRun) -> Result<(), DomainError> {
        let items: Vec<StoredItem> = run.items.iter().map(to_stored).collect();
        let items = serde_json::to_string(&items).map_err(stored)?;
        sqlx::query("UPDATE backups_runs SET finished_at = ?, state = ?, items = ? WHERE id = ?")
            .bind(run.finished_at.map(secs))
            .bind(state_text(run.state))
            .bind(items)
            .bind(run.id.0)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn list(&self, plan: PlanId, limit: u32) -> Result<Vec<BackupRun>, DomainError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT id, plan_id, started_at, finished_at, state, items FROM backups_runs \
             WHERE plan_id = ? ORDER BY id DESC LIMIT ?",
        )
        .bind(plan.0)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        rows.into_iter().map(BackupRun::try_from).collect()
    }

    async fn interrupt_unfinished(&self, at: SystemTime) -> Result<(), DomainError> {
        sqlx::query("UPDATE backups_runs SET state = 'interrupted', finished_at = ? WHERE state = 'running'")
            .bind(secs(at))
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn remember_stopped(&self, app: &AppId) -> Result<(), DomainError> {
        sqlx::query("INSERT OR IGNORE INTO backups_stopped_apps (app_id) VALUES (?)")
            .bind(app.as_str())
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn forget_stopped(&self, app: &AppId) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM backups_stopped_apps WHERE app_id = ?")
            .bind(app.as_str())
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn stopped_apps(&self) -> Result<Vec<AppId>, DomainError> {
        let ids: Vec<String> = sqlx::query_scalar("SELECT app_id FROM backups_stopped_apps ORDER BY app_id")
            .fetch_all(&self.pool)
            .await
            .map_err(db)?;
        ids.iter().map(|id| AppId::parse(id)).collect()
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::backups::{AppSelection, BackupPassword, NewPlan, PlanSettings, PlanStore, Retention};
    use lar_domain::files::RelativePath;

    use super::*;
    use crate::backups::SqlitePlanStore;
    use crate::db;

    async fn plan(pool: &SqlitePool) -> PlanId {
        let plan = NewPlan {
            settings: PlanSettings {
                profile: lar_domain::backups::BackupProfile::Legacy,
                name: "Daily".into(),
                system: true,
                apps: AppSelection::All,
                folders: vec![],
                retention: Retention::default(),
                stop_apps: true,
                schedule: Default::default(),
                restore_test: true,
            },
            folder: RelativePath::parse("Backups").unwrap(),
            password: BackupPassword::parse("a long secret phrase").unwrap(),
        };
        SqlitePlanStore::new(pool.clone())
            .insert(&plan, SystemTime::UNIX_EPOCH)
            .await
            .unwrap()
            .id
    }

    #[tokio::test]
    async fn saves_items_and_interrupts_unfinished_runs() {
        let pool = db::memory().await.unwrap();
        let plan = plan(&pool).await;
        let store = SqliteRunStore::new(pool);
        let mut run = store.start(plan, time(100)).await.unwrap();
        run.items.push(ItemResult {
            subject: Subject::App(AppId::parse("a").unwrap()),
            outcome: ItemOutcome::Done {
                snapshot: SnapshotId::parse("0123456789abcdef").unwrap(),
                added_bytes: 5,
            },
            skipped: vec!["/DATA/Media".into()],
        });
        run.items.push(ItemResult {
            subject: Subject::System,
            outcome: ItemOutcome::Failed {
                code: "internal".into(),
            },
            skipped: vec![],
        });
        store.save(&run).await.unwrap();
        assert_eq!(store.list(plan, 5).await.unwrap(), vec![run.clone()]);

        store.interrupt_unfinished(time(200)).await.unwrap();
        let got = &store.list(plan, 5).await.unwrap()[0];
        assert_eq!(got.state, RunState::Interrupted);
        assert_eq!(got.finished_at, Some(time(200)));
    }

    #[tokio::test]
    async fn keeps_the_last_fifty_runs() {
        let pool = db::memory().await.unwrap();
        let plan = plan(&pool).await;
        let store = SqliteRunStore::new(pool);
        for i in 0..55 {
            store.start(plan, time(i)).await.unwrap();
        }
        let runs = store.list(plan, 100).await.unwrap();
        assert_eq!(runs.len(), 50);
        assert_eq!(runs[0].started_at, time(54));
    }

    #[tokio::test]
    async fn remembers_stopped_apps_until_they_run_again() {
        let store = SqliteRunStore::new(db::memory().await.unwrap());
        let app = AppId::parse("photos").unwrap();
        store.remember_stopped(&app).await.unwrap();
        store.remember_stopped(&app).await.unwrap();
        assert_eq!(store.stopped_apps().await.unwrap(), std::slice::from_ref(&app));
        store.forget_stopped(&app).await.unwrap();
        assert!(store.stopped_apps().await.unwrap().is_empty());
    }
}
