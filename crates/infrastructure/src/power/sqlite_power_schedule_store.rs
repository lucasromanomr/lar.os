use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::power::{
    PowerAction, PowerSchedule, PowerScheduleStore, Repeat, TimeOfDay, parse_weekday, weekday_name,
};
use sqlx::SqlitePool;

/// The power schedule in the single-row `power_schedule` table.
#[derive(Debug, Clone)]
pub struct SqlitePowerScheduleStore {
    pool: SqlitePool,
}

impl SqlitePowerScheduleStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    enabled: bool,
    action: String,
    weekday: Option<String>,
    minute_of_day: i64,
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

impl TryFrom<Row> for PowerSchedule {
    type Error = DomainError;

    fn try_from(r: Row) -> Result<Self, DomainError> {
        let stored = |e: DomainError| DomainError::external("stored power schedule", e);
        let minutes = u16::try_from(r.minute_of_day)
            .map_err(|_| DomainError::external("stored power schedule", "minute of day"))?;
        Ok(Self {
            enabled: r.enabled,
            action: PowerAction::parse(&r.action).map_err(stored)?,
            repeat: match r.weekday.as_deref() {
                None => Repeat::Daily,
                Some(day) => Repeat::Weekly(parse_weekday(day).map_err(stored)?),
            },
            time: TimeOfDay::from_minute_of_day(minutes).map_err(stored)?,
        })
    }
}

#[async_trait]
impl PowerScheduleStore for SqlitePowerScheduleStore {
    async fn load(&self) -> Result<PowerSchedule, DomainError> {
        let row: Option<Row> =
            sqlx::query_as("SELECT enabled, action, weekday, minute_of_day FROM power_schedule WHERE id = 1")
                .fetch_optional(&self.pool)
                .await
                .map_err(db)?;
        row.map_or_else(|| Ok(PowerSchedule::default()), PowerSchedule::try_from)
    }

    async fn save(&self, s: &PowerSchedule) -> Result<(), DomainError> {
        let weekday = match s.repeat {
            Repeat::Daily => None,
            Repeat::Weekly(day) => Some(weekday_name(day)),
        };
        sqlx::query(
            "INSERT INTO power_schedule (id, enabled, action, weekday, minute_of_day, updated_at)
             VALUES (1, ?, ?, ?, ?, unixepoch())
             ON CONFLICT (id) DO UPDATE SET enabled = excluded.enabled, action = excluded.action,
                 weekday = excluded.weekday, minute_of_day = excluded.minute_of_day,
                 updated_at = excluded.updated_at",
        )
        .bind(s.enabled)
        .bind(s.action.as_str())
        .bind(weekday)
        .bind(i64::from(s.time.minute_of_day()))
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use time::Weekday;

    use super::*;
    use crate::db;

    #[tokio::test]
    async fn default_then_round_trips() {
        let store = SqlitePowerScheduleStore::new(db::memory().await.unwrap());
        assert_eq!(store.load().await.unwrap(), PowerSchedule::default());
        let weekly = PowerSchedule {
            enabled: true,
            action: PowerAction::Shutdown,
            repeat: Repeat::Weekly(Weekday::Saturday),
            time: TimeOfDay::parse("23:45").unwrap(),
        };
        store.save(&weekly).await.unwrap();
        assert_eq!(store.load().await.unwrap(), weekly);
        let daily = PowerSchedule {
            repeat: Repeat::Daily,
            ..weekly
        };
        store.save(&daily).await.unwrap();
        assert_eq!(store.load().await.unwrap(), daily);
    }
}
