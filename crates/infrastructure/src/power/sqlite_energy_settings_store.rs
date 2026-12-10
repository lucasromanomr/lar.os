use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::power::{CurrencyCode, EnergySettings, EnergySettingsStore};
use sqlx::SqlitePool;

/// Energy settings in the single-row `power_energy_settings` table.
#[derive(Debug, Clone)]
pub struct SqliteEnergySettingsStore {
    pool: SqlitePool,
}

impl SqliteEnergySettingsStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl EnergySettingsStore for SqliteEnergySettingsStore {
    async fn load(&self) -> Result<EnergySettings, DomainError> {
        let row: Option<(f64, String, f64, f64)> = sqlx::query_as(
            "SELECT tariff_per_kwh, currency, estimate_idle_watts, estimate_max_watts
             FROM power_energy_settings WHERE id = 1",
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        let Some((tariff, currency, idle, max)) = row else {
            return Ok(EnergySettings::default());
        };
        let stored = |e: DomainError| DomainError::external("stored energy settings", e);
        EnergySettings::new(tariff, CurrencyCode::parse(&currency).map_err(stored)?, idle, max)
            .map_err(stored)
    }

    async fn save(&self, s: &EnergySettings) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO power_energy_settings (id, tariff_per_kwh, currency, estimate_idle_watts, estimate_max_watts)
             VALUES (1, ?, ?, ?, ?)
             ON CONFLICT (id) DO UPDATE SET tariff_per_kwh = excluded.tariff_per_kwh,
                 currency = excluded.currency, estimate_idle_watts = excluded.estimate_idle_watts,
                 estimate_max_watts = excluded.estimate_max_watts",
        )
        .bind(s.tariff_per_kwh())
        .bind(s.currency().as_str())
        .bind(s.estimate_idle_watts())
        .bind(s.estimate_max_watts())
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
    async fn default_then_round_trips() {
        let store = SqliteEnergySettingsStore::new(db::memory().await.unwrap());
        assert_eq!(store.load().await.unwrap(), EnergySettings::default());
        let s = EnergySettings::new(1.25, CurrencyCode::parse("EUR").unwrap(), 20.0, 65.0).unwrap();
        store.save(&s).await.unwrap();
        assert_eq!(store.load().await.unwrap(), s);
    }
}
