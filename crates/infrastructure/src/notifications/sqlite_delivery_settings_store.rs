use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::notifications::{
    DeliverySettings, DeliverySettingsStore, EmailAddress, QuietHours, SmtpSecurity, SmtpSettings,
};
use sqlx::SqlitePool;

/// Delivery settings in the single-row `notifications_delivery` table.
#[derive(Debug, Clone)]
pub struct SqliteDeliverySettingsStore {
    pool: SqlitePool,
}

impl SqliteDeliverySettingsStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    smtp_host: Option<String>,
    smtp_port: Option<i64>,
    smtp_security: Option<String>,
    smtp_username: Option<String>,
    smtp_password: Option<String>,
    smtp_from: Option<String>,
    quiet_start: Option<i64>,
    quiet_end: Option<i64>,
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

impl Row {
    fn smtp(self) -> Result<Option<SmtpSettings>, DomainError> {
        let (Some(host), Some(port), Some(security), Some(from)) =
            (self.smtp_host, self.smtp_port, self.smtp_security, self.smtp_from)
        else {
            return Ok(None);
        };
        let stored = |e: DomainError| DomainError::external("stored mail server", e);
        let port = u16::try_from(port).map_err(|e| DomainError::external("stored mail server", e))?;
        SmtpSettings::new(
            &host,
            port,
            SmtpSecurity::parse(&security).map_err(stored)?,
            self.smtp_username,
            self.smtp_password,
            EmailAddress::parse(&from).map_err(stored)?,
        )
        .map(Some)
        .map_err(stored)
    }
}

#[async_trait]
impl DeliverySettingsStore for SqliteDeliverySettingsStore {
    async fn load(&self) -> Result<DeliverySettings, DomainError> {
        let row: Option<Row> = sqlx::query_as(
            "SELECT smtp_host, smtp_port, smtp_security, smtp_username, smtp_password, smtp_from,
                    quiet_start, quiet_end
             FROM notifications_delivery WHERE id = 1",
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        let Some(row) = row else {
            return Ok(DeliverySettings::default());
        };
        let quiet_hours = match (row.quiet_start, row.quiet_end) {
            (Some(s), Some(e)) => {
                let minute = |m: i64| u16::try_from(m).unwrap_or(u16::MAX);
                QuietHours::new(minute(s), minute(e)).ok()
            }
            _ => None,
        };
        Ok(DeliverySettings {
            smtp: row.smtp()?,
            quiet_hours,
        })
    }

    async fn save(&self, s: &DeliverySettings) -> Result<(), DomainError> {
        let smtp = s.smtp.as_ref();
        sqlx::query(
            "INSERT INTO notifications_delivery (id, smtp_host, smtp_port, smtp_security, smtp_username,
                 smtp_password, smtp_from, quiet_start, quiet_end)
             VALUES (1, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (id) DO UPDATE SET smtp_host = excluded.smtp_host, smtp_port = excluded.smtp_port,
                 smtp_security = excluded.smtp_security, smtp_username = excluded.smtp_username,
                 smtp_password = excluded.smtp_password, smtp_from = excluded.smtp_from,
                 quiet_start = excluded.quiet_start, quiet_end = excluded.quiet_end",
        )
        .bind(smtp.map(|m| m.host.as_str()))
        .bind(smtp.map(|m| m.port))
        .bind(smtp.map(|m| m.security.as_str()))
        .bind(smtp.and_then(|m| m.username.as_deref()))
        .bind(smtp.and_then(|m| m.password.as_deref()))
        .bind(smtp.map(|m| m.from.as_str()))
        .bind(s.quiet_hours.map(QuietHours::start))
        .bind(s.quiet_hours.map(QuietHours::end))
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

    #[tokio::test]
    async fn defaults_then_round_trips_then_clears() {
        let store = SqliteDeliverySettingsStore::new(db::memory().await.unwrap());
        assert_eq!(store.load().await.unwrap(), DeliverySettings::default());
        let s = DeliverySettings {
            smtp: Some(
                SmtpSettings::new(
                    "smtp.example.com",
                    465,
                    SmtpSecurity::Tls,
                    Some("me".into()),
                    Some("pw".into()),
                    EmailAddress::parse("lar@example.com").unwrap(),
                )
                .unwrap(),
            ),
            quiet_hours: Some(QuietHours::new(22 * 60, 7 * 60).unwrap()),
        };
        store.save(&s).await.unwrap();
        assert_eq!(store.load().await.unwrap(), s);
        store.save(&DeliverySettings::default()).await.unwrap();
        assert_eq!(store.load().await.unwrap(), DeliverySettings::default());
    }
}
