use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::automations::{
    Automation, AutomationName, AutomationPatch, AutomationStore, NewAutomation, Outcome,
};
use sqlx::SqlitePool;

use super::codec::{action_of, action_text, trigger_of, trigger_text};

/// Automations in the `automations_rules` table.
#[derive(Debug, Clone)]
pub struct SqliteAutomationStore {
    pool: SqlitePool,
}

impl SqliteAutomationStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    name: String,
    trigger: String,
    action: String,
    enabled: bool,
    last_at: Option<i64>,
    last_error: Option<String>,
}

macro_rules! columns {
    () => {
        "id, name, trigger, action, enabled, last_at, last_error"
    };
}

impl TryFrom<Row> for Automation {
    type Error = DomainError;

    fn try_from(r: Row) -> Result<Self, DomainError> {
        Ok(Self {
            id: r.id,
            name: AutomationName::new(&r.name)?,
            trigger: trigger_of(&r.trigger)?,
            action: action_of(&r.action)?,
            enabled: r.enabled,
            last: r.last_at.map(|at| Outcome {
                at,
                error: r.last_error,
            }),
        })
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

fn not_found(id: i64) -> DomainError {
    DomainError::NotFound(format!("automation {id}"))
}

#[async_trait]
impl AutomationStore for SqliteAutomationStore {
    async fn list(&self) -> Result<Vec<Automation>, DomainError> {
        let rows: Vec<Row> = sqlx::query_as(concat!(
            "SELECT ",
            columns!(),
            " FROM automations_rules ORDER BY id"
        ))
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        // A row this version can't read (written by a newer one) is skipped, not fatal.
        Ok(rows
            .into_iter()
            .filter_map(|r| Automation::try_from(r).ok())
            .collect())
    }

    async fn get(&self, id: i64) -> Result<Automation, DomainError> {
        let row: Option<Row> = sqlx::query_as(concat!(
            "SELECT ",
            columns!(),
            " FROM automations_rules WHERE id = ?"
        ))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        row.ok_or_else(|| not_found(id))?.try_into()
    }

    async fn add(&self, new: &NewAutomation) -> Result<Automation, DomainError> {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO automations_rules (name, trigger, action) VALUES (?, ?, ?) RETURNING id",
        )
        .bind(new.name.as_str())
        .bind(trigger_text(&new.trigger))
        .bind(action_text(&new.action))
        .fetch_one(&self.pool)
        .await
        .map_err(db)?;
        self.get(id).await
    }

    async fn update(&self, id: i64, patch: &AutomationPatch) -> Result<Automation, DomainError> {
        let done = sqlx::query("UPDATE automations_rules SET name = COALESCE(?, name), enabled = COALESCE(?, enabled) WHERE id = ?")
            .bind(patch.name.as_ref().map(AutomationName::as_str))
            .bind(patch.enabled)
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(not_found(id));
        }
        self.get(id).await
    }

    async fn remove(&self, id: i64) -> Result<(), DomainError> {
        let done = sqlx::query("DELETE FROM automations_rules WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(not_found(id));
        }
        Ok(())
    }

    async fn record(&self, id: i64, outcome: &Outcome) -> Result<(), DomainError> {
        sqlx::query("UPDATE automations_rules SET last_at = ?, last_error = ? WHERE id = ?")
            .bind(outcome.at)
            .bind(outcome.error.as_deref())
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::automations::{Action, Trigger};

    use super::*;
    use crate::db;

    #[tokio::test]
    async fn keeps_edits_and_the_last_run() {
        let store = SqliteAutomationStore::new(db::memory().await.unwrap());
        let a = store
            .add(&NewAutomation {
                name: AutomationName::new("Ping").unwrap(),
                trigger: Trigger::every(2).unwrap(),
                action: Action::Notify,
            })
            .await
            .unwrap();
        assert!(a.enabled && a.last.is_none());
        let off = AutomationPatch {
            enabled: Some(false),
            ..Default::default()
        };
        assert!(!store.update(a.id, &off).await.unwrap().enabled);
        store
            .record(
                a.id,
                &Outcome {
                    at: 5,
                    error: Some("docker".into()),
                },
            )
            .await
            .unwrap();
        let back = store.get(a.id).await.unwrap();
        assert_eq!(
            back.last,
            Some(Outcome {
                at: 5,
                error: Some("docker".into())
            })
        );
        assert_eq!(back.name.as_str(), "Ping");
        store.remove(a.id).await.unwrap();
        assert!(store.list().await.unwrap().is_empty());
        assert!(matches!(store.remove(a.id).await, Err(DomainError::NotFound(_))));
    }
}
